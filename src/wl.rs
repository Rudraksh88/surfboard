//! Wayland client for org_kde_plasma_window_management.
//!
//! Runs on its own thread: binds the manager, tracks mapped windows, and
//! streams task snapshots (task info + control proxy) to the GTK main thread.

use std::collections::HashMap;

use async_channel::Sender;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_plasma::plasma_window_management::client::{
    org_kde_plasma_window::{self, OrgKdePlasmaWindow},
    org_kde_plasma_window_management::{self, OrgKdePlasmaWindowManagement},
};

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
#[derive(Clone, serde::Serialize)]
pub struct Task {
    pub uuid: String,
    pub title: String,
    pub app_id: String,
    pub active: bool,
    pub minimized: bool,
}

/// One snapshot item: the serialisable task plus the proxy used to control it.
pub type Snapshot = Vec<(Task, OrgKdePlasmaWindow)>;

struct WinEntry {
    proxy: OrgKdePlasmaWindow,
    title: String,
    app_id: String,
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
    };
    // first roundtrip discovers windows; a few more let per-window
    // title/app_id/state events arrive.
    for _ in 0..4 {
        queue.roundtrip(&mut state)?;
    }
    for uuid in &state.order {
        if let Some(e) = state.map.get(uuid) {
            println!("  app_id={:?} title={:?}", e.app_id, e.title);
        }
    }
    Ok((version, state.order.len()))
}

/// Spawn the Wayland thread. Silently no-ops (logs) if the compositor does not
/// offer plasma-window-management, so the dock still runs elsewhere.
pub fn spawn(conn: Connection, tx: Sender<Snapshot>) {
    std::thread::spawn(move || {
        if let Err(e) = run(conn, tx) {
            eprintln!("[wl] window management unavailable: {e}");
        }
    });
}

fn run(conn: Connection, tx: Sender<Snapshot>) -> Result<(), Box<dyn std::error::Error>> {
    let (globals, mut queue) = registry_queue_init::<AppData>(&conn)?;
    let qh = queue.handle();
    // v13+ gives get_window_by_uuid + window_with_uuid
    let _mgmt: OrgKdePlasmaWindowManagement = globals.bind(&qh, 13..=18, ())?;

    let mut state = AppData {
        map: HashMap::new(),
        order: Vec::new(),
        tx,
        dirty: false,
    };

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
                    active: e.state & STATE_ACTIVE != 0,
                    minimized: e.state & STATE_MINIMIZED != 0,
                },
                e.proxy.clone(),
            ))
        })
        .collect()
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
