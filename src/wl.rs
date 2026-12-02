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
    wl_output::WlOutput,
    wl_region::{self, WlRegion},
    wl_registry,
    wl_shm::{self, WlShm},
    wl_shm_pool::{self, WlShmPool},
    wl_surface::{self, WlSurface},
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_plasma::plasma_virtual_desktop::client::{
    org_kde_plasma_virtual_desktop::{self, OrgKdePlasmaVirtualDesktop},
    org_kde_plasma_virtual_desktop_management::{self, OrgKdePlasmaVirtualDesktopManagement},
};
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
/// dock derives each icon's y within it as ANCHOR_H - bottom margin (0 when
/// docked) - PAD_BOTTOM - BASE. MUST stay in sync with the literal 256 in
/// `publish()`'s `mingeom` rects in stacks/ui/dock/shell.qml.
// Covers the complete normalized layout envelope (96px icon + 64px lower
// padding + 48px floating margin = 208px) without allowing a negative target.
const ANCHOR_H: i32 = 256;

// state bitfield (org_kde_plasma_window_management.state). The full field is
// carried on Task (menu toggles + capability gating); named consts for the
// bits we read here and in pins::TaskDto.
pub const STATE_ACTIVE: u32 = 0x1;
pub const STATE_MINIMIZED: u32 = 0x2;
pub const STATE_MAXIMIZED: u32 = 0x4;
pub const STATE_FULLSCREEN: u32 = 0x8;
pub const STATE_KEEP_ABOVE: u32 = 0x10;
pub const STATE_KEEP_BELOW: u32 = 0x20;
pub const STATE_ON_ALL_DESKTOPS: u32 = 0x40;
pub const STATE_CLOSEABLE: u32 = 0x100;
pub const STATE_MINIMIZABLE: u32 = 0x200;
pub const STATE_MAXIMIZABLE: u32 = 0x400;
pub const STATE_FULLSCREENABLE: u32 = 0x800;
pub const STATE_SKIPTASKBAR: u32 = 0x1000;
pub const STATE_MOVABLE: u32 = 0x8000;
pub const STATE_RESIZABLE: u32 = 0x10000;
pub const STATE_VD_CHANGEABLE: u32 = 0x20000;
pub const STATE_SKIPSWITCHER: u32 = 0x40000;

/// app_ids that are part of the shell/dock plumbing, never shown as tasks.
/// Settings is intentionally an ordinary xdg-toplevel: unlike the rendering
/// helpers it must remain discoverable after the user minimizes it.
pub const SETTINGS_APP_ID: &str = "surfboard-settings-surface";

const IGNORED_APP_IDS: &[&str] = &[
    "org.kde.plasmashell",
    "plasmashell",
    "dock.surfboard.app",
    "dock.surfboard.plate",
    "dock.surfboard.tooltip",
    "surfboard",
    "surfboard-dialog",
    "surfboard-menu",
    "surfboard-plate",
    "surfboard-tooltip",
    "surfboard_menu",
];

fn is_ignored_app_id(app_id: &str) -> bool {
    if app_id == SETTINGS_APP_ID {
        return false;
    }
    IGNORED_APP_IDS.contains(&app_id)
        || app_id.starts_with("dock.surfboard")
        || app_id.contains("surfboard")
        || app_id.contains("surfboard")
}

/// Plasma configuration windows (wallpaper settings and plasmoid/KCM cards)
/// share plasmashell's app id with the desktop, panels, and transient shell
/// UI. KWin deliberately keeps those configuration windows out of taskbars but
/// leaves them in Alt+Tab. A non-empty caption plus switcher participation is
/// the protocol-level distinction available to task-list clients.
fn is_switchable_plasma_window(app_id: &str, title: &str, state: u32) -> bool {
    matches!(app_id, "org.kde.plasmashell" | "plasmashell")
        && !title.trim().is_empty()
        && state & STATE_SKIPSWITCHER == 0
}

fn should_surface_window(state_known: bool, app_id: &str, title: &str, state: u32) -> bool {
    if !state_known || app_id.is_empty() {
        return false;
    }
    let switchable_plasma = is_switchable_plasma_window(app_id, title, state);
    (state & STATE_SKIPTASKBAR == 0 || switchable_plasma)
        && (!is_ignored_app_id(app_id) || switchable_plasma)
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
    /// Fullscreen is above panels only while it (or a transient) is active,
    /// or focus is on another output. This is separate from the menu's flag.
    pub fullscreen_above_dock: bool,
    /// Full org_kde_plasma_window state bitfield (STATE_* consts above):
    /// window-control toggles + capability gating for the context menu.
    pub state: u32,
    /// Virtual-desktop ids the window is on (protocol: empty = all desktops).
    pub desktops: Vec<String>,
    /// Activity ids the window is on (protocol: empty = all activities).
    pub activities: Vec<String>,
    /// Decoration-inclusive compositor geometry in global logical pixels.
    pub geometry: WindowGeometry,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// A virtual desktop (org_kde_plasma_virtual_desktop_management), for the
/// context menu's Desktops submenu.
#[derive(Clone, serde::Serialize)]
pub struct Desktop {
    pub id: String,
    pub name: String,
    pub position: u32,
    pub current: bool,
}

/// One task snapshot: serialisable tasks with their control proxies, plus the
/// current virtual-desktop list.
pub struct Snapshot {
    pub windows: Vec<(Task, OrgKdePlasmaWindow)>,
    pub desktops: Vec<Desktop>,
    /// KWin's "show desktop" mode (org_kde_plasma_window_management.show_desktop_changed,
    /// also sent on bind). Windows keep their geometry while it is on, so a dodging
    /// dock has to read this rather than infer it from the task list.
    pub showing_desktop: bool,
}

struct WinEntry {
    proxy: OrgKdePlasmaWindow,
    title: String,
    app_id: String,
    pid: Option<u32>,
    resource_name: String,
    process: crate::process::Identity,
    state: u32,
    desktops: Vec<String>,
    activities: Vec<String>,
    geometry: WindowGeometry,
    parent_uuid: Option<String>,
    // AppIdChanged can arrive before StateChanged. Until the state is known, a
    // skip-taskbar helper/portal can briefly look like a normal task and make
    // the dock grow for a window that should never get a tile.
    state_known: bool,
}

/// Per-window proxy user data: remembers which uuid an event belongs to.
struct WinUData {
    uuid: String,
}

struct DesktopEntry {
    id: String,
    position: u32,
    name: String,
    current: bool,
}

/// Per-desktop proxy user data: which desktop id its events belong to.
struct DesktopUData {
    id: String,
}

struct AppData {
    map: HashMap<String, WinEntry>,
    order: Vec<String>,
    desktops: Vec<DesktopEntry>,
    tx: Sender<Snapshot>,
    dirty: bool,
    showing_desktop: bool,
    // Invisible layer-shell anchor surface + plumbing. It exists solely to be a
    // positioned `panel` reference for org_kde_plasma_window.set_minimized_geometry
    // — so minimize/restore animate toward our dock icons, not the taskmanager.
    shm: Option<WlShm>,
    anchor_surface: Option<WlSurface>,
    anchor_size: (i32, i32),
    anchor_configured: bool,
    anchor_tx: Option<Sender<WlSurface>>,
    /// What makes the anchor anew after the compositor closed it.
    anchor_parts: Option<AnchorParts>,
    /// The compositor closed the anchor (its output went away, as a VT
    /// switch takes them all). It is made anew once an output is up.
    anchor_closed: bool,
    /// The wl_output globals announced now (registry names).
    outputs: Vec<u32>,
}

/// The anchor's layer-shell objects, kept to make it anew.
struct AnchorParts {
    compositor: WlCompositor,
    layer_shell: ZwlrLayerShellV1,
    layer: ZwlrLayerSurfaceV1,
}

/// Headless check: connect, bind the manager, roundtrip once. Returns the bound
/// version and task-list windows seen. Errors if the compositor filters the
/// protocol (i.e. our .desktop isn't granting access). Used by `--check-wm`.
pub fn check() -> Result<(u32, Vec<Task>, Vec<Desktop>), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<AppData>(&conn)?;
    let qh = queue.handle();
    let mgmt: OrgKdePlasmaWindowManagement = globals.bind(&qh, 13..=18, ())?;
    let version = mgmt.version();
    let _vd_mgmt: Option<OrgKdePlasmaVirtualDesktopManagement> = globals.bind(&qh, 1..=2, ()).ok();

    let (tx, _rx) = async_channel::unbounded();
    let mut state = AppData {
        map: HashMap::new(),
        order: Vec::new(),
        desktops: Vec::new(),
        tx,
        dirty: false,
        showing_desktop: false,
        shm: None,
        anchor_surface: None,
        anchor_size: (0, 0),
        anchor_configured: false,
        anchor_tx: None,
        anchor_parts: None,
        anchor_closed: false,
        outputs: Vec::new(),
    };
    // first roundtrip discovers windows; a few more let per-window
    // title/app_id/state events arrive.
    for _ in 0..4 {
        queue.roundtrip(&mut state)?;
    }
    let snap = snapshot(&state);
    let tasks = snap.windows.into_iter().map(|(task, _)| task).collect();
    Ok((version, tasks, snap.desktops))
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
    // Best-effort: without it the desktop list stays empty and the menu's
    // Desktops submenu is simply absent.
    let _vd_mgmt: Option<OrgKdePlasmaVirtualDesktopManagement> = globals.bind(&qh, 1..=2, ()).ok();

    let mut state = AppData {
        map: HashMap::new(),
        order: Vec::new(),
        desktops: Vec::new(),
        tx,
        dirty: false,
        showing_desktop: false,
        shm: None,
        anchor_surface: None,
        anchor_size: (0, 0),
        anchor_configured: false,
        anchor_tx: Some(anchor_tx),
        anchor_parts: None,
        anchor_closed: false,
        outputs: globals.contents().with_list(|list| {
            list.iter()
                .filter(|global| global.interface == WlOutput::interface().name)
                .map(|global| global.name)
                .collect()
        }),
    };

    // Create the invisible full-width anchor surface (best-effort: if any of the
    // globals are missing the dock still runs, just without retargeted minimize
    // animations). Its objects live in `state`, which makes it anew when the
    // compositor closes it.
    setup_anchor(&globals, &qh, &mut state);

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

/// KWin's Window::isActiveFullScreen rule. A fullscreen window's geometry
/// covers its output, so intersection also identifies focus on that output.
/// Keep Below takes precedence in Window::belongsToLayer.
fn fullscreen_above_dock(
    flags: u32,
    geometry: WindowGeometry,
    active_geometry: Option<WindowGeometry>,
    active_or_transient: bool,
) -> bool {
    flags & STATE_FULLSCREEN != 0
        && flags & STATE_KEEP_BELOW == 0
        && active_geometry.is_some_and(|active| {
            active_or_transient
                || !crate::visibility::Rect::from(geometry).intersects(active.into())
        })
}

fn snapshot(state: &AppData) -> Snapshot {
    // Use the unfiltered window map: a fullscreen app's active dialog may
    // skip the taskbar and still keep its parent above the dock.
    let active = state.map.values().find(|entry| entry.state & STATE_ACTIVE != 0);
    let mut active_parents = std::collections::HashSet::new();
    let mut parent = active.and_then(|entry| entry.parent_uuid.as_deref());
    while let Some(uuid) = parent {
        if !active_parents.insert(uuid) {
            break;
        }
        parent = state.map.get(uuid).and_then(|entry| entry.parent_uuid.as_deref());
    }
    let windows = state
        .order
        .iter()
        .filter_map(|uuid| {
            let e = state.map.get(uuid)?;
            if !should_surface_window(e.state_known, &e.app_id, &e.title, e.state) {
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
                    fullscreen_above_dock: fullscreen_above_dock(
                        e.state,
                        e.geometry,
                        active.map(|entry| entry.geometry),
                        e.state & STATE_ACTIVE != 0 || active_parents.contains(uuid.as_str()),
                    ),
                    state: e.state,
                    desktops: e.desktops.clone(),
                    activities: e.activities.clone(),
                    geometry: e.geometry,
                },
                e.proxy.clone(),
            ))
        })
        .collect();
    let desktops = state
        .desktops
        .iter()
        .map(|d| Desktop {
            id: d.id.clone(),
            name: d.name.clone(),
            position: d.position,
            current: d.current,
        })
        .collect();
    Snapshot {
        windows,
        desktops,
        showing_desktop: state.showing_desktop,
    }
}

/// Set up the invisible anchor layer-surface used as the minimize-geometry panel:
/// a full-width, ANCHOR_H-tall surface anchored to the true screen bottom, fully
/// click-through (empty input region) and transparent (zero-filled buffer attached
/// on configure). Best-effort — if a global is missing it no-ops and the
/// retargeting feature is simply inactive.
fn setup_anchor(
    globals: &wayland_client::globals::GlobalList,
    qh: &QueueHandle<AppData>,
    state: &mut AppData,
) -> Option<()> {
    let compositor: WlCompositor = globals.bind(qh, 1..=6, ()).ok()?;
    let shm: WlShm = globals.bind(qh, 1..=1, ()).ok()?;
    let layer_shell: ZwlrLayerShellV1 = globals.bind(qh, 1..=4, ()).ok()?;
    let (surface, layer) = map_anchor(&compositor, &layer_shell, qh);
    state.shm = Some(shm);
    state.anchor_surface = Some(surface);
    state.anchor_parts = Some(AnchorParts { compositor, layer_shell, layer });
    Some(())
}

/// The compositor closed the anchor: drop it (as the protocol asks of a
/// closed surface) and map a new one, which the host is sent on its first
/// configure, as it was the first. Windows keep their geometry until then.
fn remake_anchor(state: &mut AppData, qh: &QueueHandle<AppData>) {
    let Some(parts) = state.anchor_parts.as_mut() else { return };
    parts.layer.destroy();
    if let Some(surface) = state.anchor_surface.take() {
        surface.destroy();
    }
    let (surface, layer) = map_anchor(&parts.compositor, &parts.layer_shell, qh);
    parts.layer = layer;
    state.anchor_surface = Some(surface);
    state.anchor_size = (0, 0);
    state.anchor_configured = false;
    state.anchor_closed = false;
    eprintln!("[wl] minimize anchor made anew");
}

/// A new anchor surface, committed for its first configure.
fn map_anchor(
    compositor: &WlCompositor,
    layer_shell: &ZwlrLayerShellV1,
    qh: &QueueHandle<AppData>,
) -> (WlSurface, ZwlrLayerSurfaceV1) {
    let surface = compositor.create_surface(qh, ());
    let layer = layer_shell.get_layer_surface(
        &surface,
        None,
        Layer::Background,
        // KWin types a layer surface from its namespace; anything unrecognised is
        // WindowType::Normal, which would put this invisible full-width surface in
        // the Overview/Present Windows heap as a tile of its own. "dock" keeps it
        // out (see the icon window in main.rs); Background-layer stacking is
        // unaffected by the type.
        "dock".to_string(),
        qh,
        (),
    );
    layer.set_anchor(Anchor::Bottom | Anchor::Left | Anchor::Right);
    layer.set_size(0, ANCHOR_H as u32); // 0 width + left/right anchor = full output width
    layer.set_exclusive_zone(-1); // sit at the true screen edge, reserve nothing
    let region = compositor.create_region(qh, ()); // empty -> click-through
    surface.set_input_region(Some(&region));
    region.destroy();
    surface.commit(); // triggers the first configure
    (surface, layer)
}

/// A zero-filled (fully transparent) ARGB8888 wl_buffer of w x h, backed by a
/// tmpfs file in XDG_RUNTIME_DIR (unlinked immediately; the open fd keeps it).
fn make_transparent_buffer(
    shm: &WlShm,
    qh: &QueueHandle<AppData>,
    w: i32,
    h: i32,
) -> Option<WlBuffer> {
    let w = w.max(1);
    let h = h.max(1);
    let stride = w * 4;
    let size = stride * h;
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let path = format!("{dir}/surfboard-anchor-{}", std::process::id());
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

// The outputs coming and going, for the anchor: a closed one is made anew
// when the first output is back.
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for AppData {
    fn event(
        state: &mut Self,
        _: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global { name, interface, .. } if interface == WlOutput::interface().name => {
                state.outputs.push(name);
                if state.anchor_closed {
                    remake_anchor(state, qh);
                }
            }
            wl_registry::Event::GlobalRemove { name } => state.outputs.retain(|output| *output != name),
            _ => {}
        }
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
        if let org_kde_plasma_window_management::Event::ShowDesktopChanged { state: mode } = event
        {
            let showing = mode != 0;
            if state.showing_desktop != showing {
                state.showing_desktop = showing;
                state.dirty = true;
            }
            return;
        }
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
                    desktops: Vec::new(),
                    activities: Vec::new(),
                    geometry: WindowGeometry::default(),
                    parent_uuid: None,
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
            Event::ParentWindow { parent } => {
                if let Some(e) = state.map.get_mut(&data.uuid) {
                    e.parent_uuid = parent
                        .and_then(|proxy| proxy.data::<WinUData>().map(|data| data.uuid.clone()));
                }
            }
            Event::VirtualDesktopEntered { id } => {
                if let Some(e) = state.map.get_mut(&data.uuid) {
                    if !e.desktops.contains(&id) {
                        e.desktops.push(id);
                    }
                }
            }
            // upstream XML names this argument `is` (typo for `id`); the
            // generated binding follows the XML.
            Event::VirtualDesktopLeft { is } => {
                if let Some(e) = state.map.get_mut(&data.uuid) {
                    e.desktops.retain(|d| d != &is);
                }
            }
            Event::ActivityEntered { id } => {
                if let Some(e) = state.map.get_mut(&data.uuid) {
                    if !e.activities.contains(&id) {
                        e.activities.push(id);
                    }
                }
            }
            Event::ActivityLeft { id } => {
                if let Some(e) = state.map.get_mut(&data.uuid) {
                    e.activities.retain(|a| a != &id);
                }
            }
            Event::Geometry {
                x,
                y,
                width,
                height,
            } => {
                if let Some(e) = state.map.get_mut(&data.uuid) {
                    e.geometry = WindowGeometry {
                        x,
                        y,
                        width: width.min(i32::MAX as u32) as i32,
                        height: height.min(i32::MAX as u32) as i32,
                    };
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

// --- virtual desktops: the management global announces desktops; each desktop
// object then streams its id/name/active state. Feeds the snapshot's desktop
// list for the context menu's Desktops submenu. ---
impl Dispatch<OrgKdePlasmaVirtualDesktopManagement, ()> for AppData {
    fn event(
        state: &mut Self,
        mgmt: &OrgKdePlasmaVirtualDesktopManagement,
        event: org_kde_plasma_virtual_desktop_management::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use org_kde_plasma_virtual_desktop_management::Event;
        match event {
            Event::DesktopCreated {
                desktop_id,
                position,
            } => {
                // Realising the desktop object subscribes us to its name /
                // activated stream; the proxy itself needs no bookkeeping.
                let _ = mgmt.get_virtual_desktop(
                    desktop_id.clone(),
                    qh,
                    DesktopUData {
                        id: desktop_id.clone(),
                    },
                );
                state.desktops.push(DesktopEntry {
                    id: desktop_id,
                    position,
                    name: String::new(),
                    current: false,
                });
                state.desktops.sort_by_key(|d| d.position);
                state.dirty = true;
            }
            Event::DesktopRemoved { desktop_id } => {
                state.desktops.retain(|d| d.id != desktop_id);
                state.dirty = true;
            }
            Event::Done => state.dirty = true,
            _ => {}
        }
    }
}

impl Dispatch<OrgKdePlasmaVirtualDesktop, DesktopUData> for AppData {
    fn event(
        state: &mut Self,
        _: &OrgKdePlasmaVirtualDesktop,
        event: org_kde_plasma_virtual_desktop::Event,
        data: &DesktopUData,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use org_kde_plasma_virtual_desktop::Event;
        match event {
            Event::Name { name } => {
                if let Some(d) = state.desktops.iter_mut().find(|d| d.id == data.id) {
                    d.name = name;
                }
            }
            Event::Activated => {
                for d in &mut state.desktops {
                    d.current = d.id == data.id;
                }
            }
            Event::Deactivated => {
                if let Some(d) = state.desktops.iter_mut().find(|d| d.id == data.id) {
                    d.current = false;
                }
            }
            Event::Removed => {
                state.desktops.retain(|d| d.id != data.id);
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
        if let zwlr_layer_surface_v1::Event::Closed = event {
            // The output went away. Make it anew on another output now, or
            // once one is back (the registry's next wl_output).
            eprintln!("[wl] the compositor closed the minimize anchor; it is made anew once an output is up");
            state.anchor_closed = true;
            if !state.outputs.is_empty() {
                remake_anchor(state, qh);
            }
            return;
        }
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
            let (Some(shm), Some(surface)) = (state.shm.clone(), state.anchor_surface.clone())
            else {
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
    fn event(
        _: &mut Self,
        _: &WlCompositor,
        _: wl_compositor::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<WlSurface, ()> for AppData {
    fn event(
        _: &mut Self,
        _: &WlSurface,
        _: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<WlRegion, ()> for AppData {
    fn event(
        _: &mut Self,
        _: &WlRegion,
        _: wl_region::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<WlShm, ()> for AppData {
    fn event(
        _: &mut Self,
        _: &WlShm,
        _: wl_shm::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<WlShmPool, ()> for AppData {
    fn event(
        _: &mut Self,
        _: &WlShmPool,
        _: wl_shm_pool::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<WlBuffer, ()> for AppData {
    fn event(
        _: &mut Self,
        _: &WlBuffer,
        _: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<ZwlrLayerShellV1, ()> for AppData {
    fn event(
        _: &mut Self,
        _: &ZwlrLayerShellV1,
        _: zwlr_layer_shell_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_stacking_follows_focus_transients_and_output() {
        let screen = WindowGeometry { x: 0, y: 0, width: 1920, height: 1080 };
        let other_output = WindowGeometry { x: 1920, ..screen };
        assert!(fullscreen_above_dock(STATE_FULLSCREEN, screen, Some(screen), true));
        // A different active window on this output lowers inactive fullscreen.
        assert!(!fullscreen_above_dock(STATE_FULLSCREEN, screen, Some(screen), false));
        assert!(fullscreen_above_dock(STATE_FULLSCREEN, screen, Some(other_output), false));
        // An active transient keeps its fullscreen parent raised.
        let dialog = WindowGeometry { x: 500, y: 300, width: 400, height: 200 };
        assert!(fullscreen_above_dock(STATE_FULLSCREEN, screen, Some(dialog), true));
        assert!(!fullscreen_above_dock(STATE_FULLSCREEN, screen, None, false));
        assert!(!fullscreen_above_dock(STATE_MAXIMIZED, screen, Some(screen), true));
        assert!(!fullscreen_above_dock(
            STATE_FULLSCREEN | STATE_KEEP_BELOW, screen, Some(screen), true,
        ));
    }

    #[test]
    fn settings_toplevel_is_visible_but_render_helpers_are_not() {
        assert!(!is_ignored_app_id(SETTINGS_APP_ID));
        assert!(is_ignored_app_id("surfboard-plate"));
        assert!(is_ignored_app_id("surfboard-tooltip"));
        assert!(is_ignored_app_id("dock.surfboard.thumbnail"));
        assert!(is_ignored_app_id("org.kde.plasmashell"));
        assert!(!is_ignored_app_id("org.example.Application"));
    }

    #[test]
    fn switchable_plasma_configuration_windows_are_tasks_but_shell_surfaces_are_not() {
        let shell = "org.kde.plasmashell";

        assert!(should_surface_window(
            true,
            shell,
            "Desktop and Wallpaper",
            STATE_SKIPTASKBAR,
        ));
        assert!(should_surface_window(
            true,
            shell,
            "Digital Clock Settings",
            STATE_SKIPTASKBAR | STATE_RESIZABLE,
        ));

        // The desktop is switcher-eligible in KWin but has no caption; panels
        // and transient shell UI explicitly opt out of the switcher.
        assert!(!should_surface_window(true, shell, "", STATE_SKIPTASKBAR));
        assert!(!should_surface_window(
            true,
            shell,
            "Panel",
            STATE_SKIPTASKBAR | STATE_SKIPSWITCHER,
        ));
        assert!(!should_surface_window(
            true,
            "org.example.Portal",
            "Chooser",
            STATE_SKIPTASKBAR,
        ));
    }
}
