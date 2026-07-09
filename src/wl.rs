//! Wayland client for org_kde_plasma_window_management.
//!
//! Runs on its own thread: binds the manager, tracks mapped windows, and
//! streams task snapshots (task info + control proxy) to the GTK main thread.

use std::collections::HashMap;
use std::os::fd::AsFd;

use async_channel::Sender;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{
    wl_buffer::{self, WlBuffer},
    wl_compositor::{self, WlCompositor},
    wl_region::{self, WlRegion},
    wl_registry,
    wl_shm::{self, WlShm},
    wl_shm_pool::{self, WlShmPool},
    wl_surface::{self, WlSurface},
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_plasma::plasma_window_management::client::{
    org_kde_plasma_window::{self, OrgKdePlasmaWindow},
    org_kde_plasma_window_management::{self, OrgKdePlasmaWindowManagement},
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{self, Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, Anchor, ZwlrLayerSurfaceV1},
};

/// Height (px) of the invisible anchor surface used as the panel reference for
/// minimize-geometry. Anchored to the true screen bottom (margin 0), so the
/// frontend derives each icon's y within it as ANCHOR_H - MARGIN_BOTTOM - PADY -
/// BASE. MUST stay in sync with ANCHOR_H in App.svelte.
const ANCHOR_H: i32 = 128;

// state bitfield (org_kde_plasma_window_management.state)
const STATE_ACTIVE: u32 = 0x1;
const STATE_MINIMIZED: u32 = 0x2;
const STATE_SKIPTASKBAR: u32 = 0x1000;

/// app_ids that are part of the shell/dock plumbing, never shown as tasks.
const IGNORED_APP_IDS: &[&str] = &[
    "org.kde.plasmashell",
    "org.dock.svelte",
    "org.dock.svelte.plate",
    "svelte-dock",
    "svelte-dock-menu",
    "svelte-dock-plate",
    "svelte_dock_menu",
];

fn is_ignored_app_id(app_id: &str) -> bool {
    IGNORED_APP_IDS.contains(&app_id)
        || app_id.starts_with("org.dock.svelte")
        || app_id.contains("svelte-dock")
        || app_id.contains("svelte_dock")
}

/// A window entry surfaced to the frontend.
#[derive(Clone)]
pub struct Task {
    pub uuid: String,
    pub title: String,
    pub app_id: String,
    pub pid: Option<u32>,
    pub resource_name: String,
    pub process: crate::process::Identity,
    pub active: bool,
    pub minimized: bool,
}

/// One snapshot item: the serialisable task plus the proxy used to control it.
pub type Snapshot = Vec<(Task, OrgKdePlasmaWindow)>;

struct WinEntry {
    proxy: OrgKdePlasmaWindow,
    title: String,
    app_id: String,
    pid: Option<u32>,
    resource_name: String,
    process: crate::process::Identity,
    state: u32,
    // AppIdChanged can arrive before StateChanged. Until the state is known, a
    // skip-taskbar helper/portal can briefly look like a normal task and make
    // the dock grow for a window that should never get a tile.
    state_known: bool,
}

/// Per-window proxy user data: remembers which uuid an event belongs to.
struct WinUData {
    uuid: String,
}

struct AppData {
    map: HashMap<String, WinEntry>,
    order: Vec<String>,
    tx: Sender<Snapshot>,
    dirty: bool,
    // Invisible layer-shell anchor surface + plumbing. It exists solely to be a
    // positioned `panel` reference for org_kde_plasma_window.set_minimized_geometry
    // — so minimize/restore animate toward our dock icons, not the taskmanager.
    shm: Option<WlShm>,
    anchor_surface: Option<WlSurface>,
    anchor_size: (i32, i32),
    anchor_configured: bool,
    anchor_tx: Option<Sender<WlSurface>>,
}

/// Headless check: connect, bind the manager, roundtrip once. Returns the bound
/// version and the number of windows seen. Errors if the compositor filters the
/// protocol (i.e. our .desktop isn't granting access). Used by `--check-wm`.
pub fn check() -> Result<(u32, usize), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<AppData>(&conn)?;
    let qh = queue.handle();
    let mgmt: OrgKdePlasmaWindowManagement = globals.bind(&qh, 13..=18, ())?;
    let version = mgmt.version();

    let (tx, _rx) = async_channel::unbounded();
    let mut state = AppData {
        map: HashMap::new(),
        order: Vec::new(),
        tx,
        dirty: false,
        shm: None,
        anchor_surface: None,
        anchor_size: (0, 0),
        anchor_configured: false,
        anchor_tx: None,
    };
    // first roundtrip discovers windows; a few more let per-window
    // title/app_id/state events arrive.
    for _ in 0..4 {
        queue.roundtrip(&mut state)?;
    }
    for uuid in &state.order {
        if let Some(e) = state.map.get(uuid) {
            println!(
                "  app_id={:?} title={:?} pid={:?} resource={:?} process={:?} exe={:?}",
                e.app_id,
                e.title,
                e.pid,
                e.resource_name,
                e.process.name,
                e.process.executable
            );
        }
    }
    Ok((version, state.order.len()))
}

/// Spawn the Wayland thread. Silently no-ops (logs) if the compositor does not
/// offer plasma-window-management, so the dock still runs elsewhere.
pub fn spawn(conn: Connection, tx: Sender<Snapshot>, anchor_tx: Sender<WlSurface>) {
    std::thread::spawn(move || {
        if let Err(e) = run(conn, tx, anchor_tx) {
            eprintln!("[wl] window management unavailable: {e}");
        }
    });
}

fn run(
    conn: Connection,
    tx: Sender<Snapshot>,
    anchor_tx: Sender<WlSurface>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (globals, mut queue) = registry_queue_init::<AppData>(&conn)?;
    let qh = queue.handle();
    // v13+ gives get_window_by_uuid + window_with_uuid
    let _mgmt: OrgKdePlasmaWindowManagement = globals.bind(&qh, 13..=18, ())?;

    let mut state = AppData {
        map: HashMap::new(),
        order: Vec::new(),
        tx,
        dirty: false,
        shm: None,
        anchor_surface: None,
        anchor_size: (0, 0),
        anchor_configured: false,
        anchor_tx: Some(anchor_tx),
    };

    // Create the invisible full-width anchor surface (best-effort: if any of the
    // globals are missing the dock still runs, just without retargeted minimize
    // animations). Kept as locals for the lifetime of this (infinitely looping) fn.
    let _anchor_keepalive = setup_anchor(&globals, &qh, &mut state);

    loop {
        queue.blocking_dispatch(&mut state)?;
        if state.dirty {
            state.dirty = false;
            if state.tx.send_blocking(snapshot(&state)).is_err() {
                break; // receiver dropped, dock is shutting down
            }
        }
    }
    Ok(())
}

fn snapshot(state: &AppData) -> Snapshot {
    state
        .order
        .iter()
        .filter_map(|uuid| {
            let e = state.map.get(uuid)?;
            if !e.state_known
                || e.app_id.is_empty()
                || e.state & STATE_SKIPTASKBAR != 0
                || is_ignored_app_id(&e.app_id)
            {
                return None;
            }
            Some((
                Task {
                    uuid: uuid.clone(),
                    title: e.title.clone(),
                    app_id: e.app_id.clone(),
                    pid: e.pid,
                    resource_name: e.resource_name.clone(),
                    process: e.process.clone(),
                    active: e.state & STATE_ACTIVE != 0,
                    minimized: e.state & STATE_MINIMIZED != 0,
                },
                e.proxy.clone(),
            ))
        })
        .collect()
}

/// Set up the invisible anchor layer-surface used as the minimize-geometry panel:
/// a full-width, ANCHOR_H-tall surface anchored to the true screen bottom, fully
/// click-through (empty input region) and transparent (zero-filled buffer attached
/// on configure). Returns the proxies to keep alive; best-effort — if a global is
/// missing it no-ops and the retargeting feature is simply inactive.
fn setup_anchor(
    globals: &wayland_client::globals::GlobalList,
    qh: &QueueHandle<AppData>,
    state: &mut AppData,
) -> Option<(WlCompositor, ZwlrLayerShellV1, ZwlrLayerSurfaceV1)> {
    let compositor: WlCompositor = globals.bind(qh, 1..=6, ()).ok()?;
    let shm: WlShm = globals.bind(qh, 1..=1, ()).ok()?;
    let layer_shell: ZwlrLayerShellV1 = globals.bind(qh, 1..=4, ()).ok()?;

    let surface = compositor.create_surface(qh, ());
    let layer = layer_shell.get_layer_surface(
        &surface,
        None,
        Layer::Background,
        "svelte-dock-anchor".to_string(),
        qh,
        (),
    );
    layer.set_anchor(Anchor::Bottom | Anchor::Left | Anchor::Right);
    layer.set_size(0, ANCHOR_H as u32); // 0 width + left/right anchor = full output width
    layer.set_exclusive_zone(-1); // sit at the true screen edge, reserve nothing
    let region = compositor.create_region(qh, ()); // empty -> click-through
    surface.set_input_region(Some(&region));
    surface.commit(); // triggers the first configure

    state.shm = Some(shm);
    state.anchor_surface = Some(surface);
    Some((compositor, layer_shell, layer))
}

/// A zero-filled (fully transparent) ARGB8888 wl_buffer of w x h, backed by a
/// tmpfs file in XDG_RUNTIME_DIR (unlinked immediately; the open fd keeps it).
fn make_transparent_buffer(shm: &WlShm, qh: &QueueHandle<AppData>, w: i32, h: i32) -> Option<WlBuffer> {
    let w = w.max(1);
    let h = h.max(1);
    let stride = w * 4;
    let size = stride * h;
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let path = format!("{dir}/svelte-dock-anchor-{}", std::process::id());
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .ok()?;
    let _ = std::fs::remove_file(&path); // unlink; the open fd keeps the storage alive
    file.set_len(size as u64).ok()?; // fresh file -> zero-filled -> fully transparent
    let pool = shm.create_pool(file.as_fd(), size, qh, ());
    let buffer = pool.create_buffer(0, w, h, stride, wl_shm::Format::Argb8888, qh, ());
    pool.destroy(); // buffer retains the backing until released
    Some(buffer)
}

// registry_queue_init requires this; we don't track dynamic globals.
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for AppData {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<OrgKdePlasmaWindowManagement, ()> for AppData {
    fn event(
        state: &mut Self,
        mgmt: &OrgKdePlasmaWindowManagement,
        event: org_kde_plasma_window_management::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let org_kde_plasma_window_management::Event::WindowWithUuid { uuid, .. } = event {
            let proxy = mgmt.get_window_by_uuid(uuid.clone(), qh, WinUData { uuid: uuid.clone() });
            state.map.insert(
                uuid.clone(),
                WinEntry {
                    proxy,
                    title: String::new(),
                    app_id: String::new(),
                    pid: None,
                    resource_name: String::new(),
                    process: crate::process::Identity::default(),
                    state: 0,
                    state_known: false,
                },
            );
            state.order.push(uuid);
            state.dirty = true;
        }
    }
}

impl Dispatch<OrgKdePlasmaWindow, WinUData> for AppData {
    fn event(
        state: &mut Self,
        _: &OrgKdePlasmaWindow,
        event: org_kde_plasma_window::Event,
        data: &WinUData,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use org_kde_plasma_window::Event;
        match event {
            Event::TitleChanged { title } => {
                if let Some(e) = state.map.get_mut(&data.uuid) {
                    e.title = title;
                }
            }
            Event::AppIdChanged { app_id } => {
                if let Some(e) = state.map.get_mut(&data.uuid) {
                    e.app_id = app_id;
                }
            }
            Event::PidChanged { pid } => {
                if let Some(e) = state.map.get_mut(&data.uuid) {
                    e.pid = Some(pid);
                    e.process = crate::process::resolve(pid);
                }
            }
            Event::ResourceNameChanged { resource_name } => {
                if let Some(e) = state.map.get_mut(&data.uuid) {
                    e.resource_name = resource_name;
                }
            }
            Event::StateChanged { flags } => {
                if let Some(e) = state.map.get_mut(&data.uuid) {
                    e.state = flags;
                    e.state_known = true;
                }
            }
            Event::Unmapped => {
                state.map.remove(&data.uuid);
                state.order.retain(|u| u != &data.uuid);
            }
            _ => {}
        }
        state.dirty = true;
    }
}

// --- anchor surface: on configure, (re)attach a transparent buffer sized to the
// surface, then hand the mapped surface to the main thread the first time. ---
impl Dispatch<ZwlrLayerSurfaceV1, ()> for AppData {
    fn event(
        state: &mut Self,
        layer: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let zwlr_layer_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } = event
        {
            layer.ack_configure(serial);
            let w = if width == 0 { 1920 } else { width as i32 };
            let h = if height == 0 { ANCHOR_H } else { height as i32 };
            if state.anchor_size == (w, h) {
                return; // already mapped at this size; nothing to redraw
            }
            let (Some(shm), Some(surface)) = (state.shm.clone(), state.anchor_surface.clone()) else {
                return;
            };
            let Some(buffer) = make_transparent_buffer(&shm, qh, w, h) else {
                return;
            };
            surface.attach(Some(&buffer), 0, 0);
            surface.damage_buffer(0, 0, w, h);
            surface.commit();
            state.anchor_size = (w, h);
            // first successful map -> publish the surface as the minimize panel
            if !state.anchor_configured {
                state.anchor_configured = true;
                if let Some(tx) = state.anchor_tx.as_ref() {
                    let _ = tx.send_blocking(surface);
                }
            }
        }
    }
}

// The remaining anchor-surface objects have no events we act on.
impl Dispatch<WlCompositor, ()> for AppData {
    fn event(_: &mut Self, _: &WlCompositor, _: wl_compositor::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlSurface, ()> for AppData {
    fn event(_: &mut Self, _: &WlSurface, _: wl_surface::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlRegion, ()> for AppData {
    fn event(_: &mut Self, _: &WlRegion, _: wl_region::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlShm, ()> for AppData {
    fn event(_: &mut Self, _: &WlShm, _: wl_shm::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlShmPool, ()> for AppData {
    fn event(_: &mut Self, _: &WlShmPool, _: wl_shm_pool::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlBuffer, ()> for AppData {
    fn event(_: &mut Self, _: &WlBuffer, _: wl_buffer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<ZwlrLayerShellV1, ()> for AppData {
    fn event(_: &mut Self, _: &ZwlrLayerShellV1, _: zwlr_layer_shell_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
