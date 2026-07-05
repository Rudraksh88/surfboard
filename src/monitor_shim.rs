//! High-refresh unlock for WebKitGTK via GDK symbol interposition.
//!
//! WebKitGTK's UIProcess `DisplayVBlankMonitorDRM` binds a monitor to its DRM CRTC by
//! matching `gdk_monitor_get_width_mm()`/`height_mm()` *exactly* against the DRM
//! connector's EDID `mmWidth`/`mmHeight` (see WebKit's
//! `UIProcess/glib/DisplayVBlankMonitorDRM.cpp`, `findCrtc()`). On KWin the `wl_output`
//! physical size is normalized to the panel's aspect ratio (e.g. 312x195mm) while the
//! raw EDID the DRM node reports differs (e.g. 310x200mm). The exact-equality match then
//! fails — "no drm node with CRTC found" — so WebKit abandons hardware vblank and drives
//! rendering off a fixed 60fps timer, capping the whole webview at 60Hz on a 120Hz panel.
//!
//! We interpose `gdk_monitor_get_{width,height}_mm` process-wide (the executable is first
//! in the dynamic global scope, so its definitions preempt libgtk's — this needs the
//! `-rdynamic` link arg added in build.rs) and return the connector's real EDID physical
//! size, read from `/sys/class/drm/<card>-<connector>/edid`. That makes WebKit's match
//! succeed so it locks onto true hardware vblank. Anything else that reads monitor mm
//! gets the genuine EDID size, which is harmless. We fall through to the real GDK value
//! whenever the EDID can't be read, so on machines where the sizes already agree — or
//! where sysfs is unavailable — this is inert.

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::{Mutex, OnceLock};

extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}
const RTLD_NEXT: *mut c_void = -1isize as *mut c_void;
const RTLD_DEFAULT: *mut c_void = std::ptr::null_mut();

type MmFn = unsafe extern "C" fn(*mut c_void) -> c_int;
type ConnectorFn = unsafe extern "C" fn(*mut c_void) -> *const c_char;

/// Log the physical sizes we'll report (and, by referencing this module, ensure the
/// interposed symbols below are linked into the binary).
pub fn init() {
    for (conn, w, h) in connected_outputs() {
        eprintln!(
            "[refresh] {conn}: reporting EDID physical size {w}x{h}mm to WebKit so its DRM \
             vblank monitor can bind the CRTC (real display refresh, not a 60fps timer)"
        );
    }
}

#[no_mangle]
pub extern "C" fn gdk_monitor_get_width_mm(monitor: *mut c_void) -> c_int {
    edid_axis(monitor, Axis::Width).unwrap_or_else(|| real_mm(monitor, b"gdk_monitor_get_width_mm\0"))
}

#[no_mangle]
pub extern "C" fn gdk_monitor_get_height_mm(monitor: *mut c_void) -> c_int {
    edid_axis(monitor, Axis::Height)
        .unwrap_or_else(|| real_mm(monitor, b"gdk_monitor_get_height_mm\0"))
}

#[derive(Clone, Copy)]
enum Axis {
    Width,
    Height,
}

fn edid_axis(monitor: *mut c_void, axis: Axis) -> Option<c_int> {
    if monitor.is_null() {
        return None;
    }
    let name = connector_name(monitor)?;
    let (w, h) = edid_mm(&name)?;
    Some(match axis {
        Axis::Width => w,
        Axis::Height => h,
    })
}

/// Call the real libgtk implementation (next in resolution order after ours).
fn real_mm(monitor: *mut c_void, name: &[u8]) -> c_int {
    let p = unsafe { dlsym(RTLD_NEXT, name.as_ptr() as *const c_char) };
    if p.is_null() {
        return 0;
    }
    let f: MmFn = unsafe { std::mem::transmute::<*mut c_void, MmFn>(p) };
    unsafe { f(monitor) }
}

fn connector_name(monitor: *mut c_void) -> Option<String> {
    static FN: OnceLock<usize> = OnceLock::new();
    let addr = *FN.get_or_init(|| unsafe {
        dlsym(RTLD_DEFAULT, b"gdk_monitor_get_connector\0".as_ptr() as *const c_char) as usize
    });
    if addr == 0 {
        return None;
    }
    let f: ConnectorFn = unsafe { std::mem::transmute::<usize, ConnectorFn>(addr) };
    let ptr = unsafe { f(monitor) };
    if ptr.is_null() {
        return None;
    }
    Some(unsafe { CStr::from_ptr(ptr) }.to_str().ok()?.to_string())
}

/// EDID physical size (mm) for a connector name (e.g. "eDP-1"), cached per connector.
fn edid_mm(connector: &str) -> Option<(c_int, c_int)> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<(c_int, c_int)>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(v) = cache.lock().unwrap().get(connector) {
        return *v;
    }
    let v = read_connector_edid_mm(connector);
    cache.lock().unwrap().insert(connector.to_string(), v);
    v
}

fn read_connector_edid_mm(connector: &str) -> Option<(c_int, c_int)> {
    for entry in std::fs::read_dir("/sys/class/drm").ok()?.flatten() {
        let file = entry.file_name();
        let dir = file.to_string_lossy();
        // sysfs names outputs "card<N>-<connector>"; strip the card prefix.
        if dir.splitn(2, '-').nth(1) == Some(connector) {
            let edid = std::fs::read(entry.path().join("edid")).ok()?;
            return parse_edid_mm(&edid);
        }
    }
    None
}

/// Physical size (mm) from an EDID base block, matching what the kernel reports as the
/// DRM connector's `mmWidth`/`mmHeight` — which is WebKit's comparison target. The kernel
/// derives those from the EDID basic-parameters physical size (cm*10), so prefer that.
/// An EDID's detailed-timing image size can differ (it's what KWin/GDK report instead,
/// hence the mismatch we're correcting); fall back to it only when cm is absent.
fn parse_edid_mm(edid: &[u8]) -> Option<(c_int, c_int)> {
    if edid.len() < 128 {
        return None;
    }
    let (wcm, hcm) = (edid[21] as c_int, edid[22] as c_int); // basic params, in cm
    if wcm > 0 && hcm > 0 {
        return Some((wcm * 10, hcm * 10));
    }
    const DTD: usize = 0x36; // first detailed timing descriptor
    let hlo = edid[DTD + 12] as c_int;
    let vlo = edid[DTD + 13] as c_int;
    let hi = edid[DTD + 14] as c_int;
    let w = ((hi >> 4) << 8) | hlo;
    let h = ((hi & 0x0f) << 8) | vlo;
    (w > 0 && h > 0).then_some((w, h))
}

/// Connected DRM outputs and their EDID physical mm, for the startup log.
fn connected_outputs() -> Vec<(String, c_int, c_int)> {
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir("/sys/class/drm") else {
        return out;
    };
    for entry in dir.flatten() {
        let file = entry.file_name();
        let name = file.to_string_lossy();
        let Some(conn) = name.splitn(2, '-').nth(1).map(str::to_string) else {
            continue;
        };
        let status = std::fs::read_to_string(entry.path().join("status")).unwrap_or_default();
        if status.trim() != "connected" {
            continue;
        }
        if let Ok(edid) = std::fs::read(entry.path().join("edid")) {
            if let Some((w, h)) = parse_edid_mm(&edid) {
                out.push((conn, w, h));
            }
        }
    }
    out
}
