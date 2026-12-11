mod activities;
mod apps;
mod bridge;
mod config;
mod control;
mod default_pins;
mod dock_frontend;
mod dock_icons;
mod dock_qml;
mod dock_view;
mod folder_icon;
mod icon_resample;
mod image_codec;
mod icon_stacking;
mod launcher;
mod launch_watch;
mod mpris;
mod notify;
mod pinning;
mod stacks;
mod stack_runtime;
mod stack_settings;
mod stack_style;
mod tooltip_measure;
mod pins;
mod places;
mod plate_blur;
mod portal;
mod presets;
mod preset_file;
mod process;
mod recents;
mod paths;
mod settings_surface;
mod settings_icons;
mod settings_view;
mod settings_zoom;
mod visibility;
mod wl;
mod edge;
mod rt;
mod xdg;
mod uri;
mod keyfile;
mod desktop_app;
mod mime;
mod mounts;
#[cfg(test)]
mod gio_parity_tests;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use base64::prelude::*;
use std::process::ExitCode;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::Connection;
use wayland_protocols_plasma::plasma_window_management::client::org_kde_plasma_window::OrgKdePlasmaWindow;
use dock_view::DockView;
use settings_view::SettingsView;

use pins::{Pin, PinDto};

const APP_ID: &str = "dock.surfboard.app";

/// How long the frontend's slide stream may go quiet before the host stops
/// waiting and completes the slide itself. See `arm_slide_deadline`.
const SLIDE_SILENCE_MS: u64 = 250;

type ProxyMap = Rc<RefCell<HashMap<String, OrgKdePlasmaWindow>>>;

struct SettingsSession {
    /// The Settings process (src/settings_view.rs).
    webview: SettingsView,
    runtime: Rc<RefCell<AdvancedRuntimeStatus>>,
    /// The part of the snapshot that comes from the preset store, cached.
    /// `settings_changed` runs on every preview tick — a slider drag would
    /// otherwise re-read the presets directory per frame.
    presets: RefCell<PresetView>,
    /// Kept so the cached baseline can re-read itself; see `sync_baseline`.
    preset_store: Rc<RefCell<presets::Store>>,
}

impl SettingsSession {
    /// Re-read the baseline when the active preset changed under us.
    ///
    /// The list of names only changes when a handler touches the store, and
    /// those all go through `preset_state_changed`. The BASELINE also moves
    /// when a preset is merely loaded or defaults restored — paths that run
    /// through `apply_complete_dock_settings` and have no business knowing
    /// about a cache. Leaving that to "remember to call the right helper" is
    /// how loading a preset left every changed-value dot lit against the
    /// previous baseline. One string compare per push, and a file read only
    /// when the answer actually changed.
    fn sync_baseline(&self, config: &config::Config) {
        if !self.presets.borrow().baseline_is_stale(config) {
            return;
        }
        let baseline =
            presets::baseline_settings(config, &mut self.preset_store.borrow_mut());
        let mut view = self.presets.borrow_mut();
        view.baseline = baseline;
        view.baseline_for = config.active_preset.clone();
    }
}

/// Preset names for the list, plus the settings the changed-value dots measure
/// against. Everything the Settings page needs about presets that is not a
/// preset's own settings — which it never asks for.
#[derive(Default)]
struct PresetView {
    /// One row each: name, when it was saved, which build wrote it. Never a
    /// preset's settings — the page has no use for those and shipping them is
    /// what made this payload 80% presets when they lived in the config.
    rows: Vec<serde_json::Value>,
    baseline: config::DockSettings,
    /// Which active preset `baseline` was read for, so a push can tell whether
    /// it still describes the config it is about to ship.
    baseline_for: Option<String>,
    /// Shown in the Settings page: the folder is the list now, so where it is
    /// stops being an implementation detail.
    dir: String,
}

impl PresetView {
    /// Whether `baseline` still describes this config. The baseline is a
    /// preset's contents, so it moves whenever the ACTIVE PRESET changes —
    /// loading one, restoring defaults, or deleting the active one — not only
    /// when the store is written.
    fn baseline_is_stale(&self, config: &config::Config) -> bool {
        self.baseline_for != config.active_preset
    }

    fn build(config: &config::Config, store: &mut presets::Store) -> Self {
        Self {
            rows: store
                .entries()
                .iter()
                .map(|entry| {
                    serde_json::json!({
                        "name": entry.name,
                        "saved_ms": entry.saved_ms,
                        "version": entry.app_version,
                    })
                })
                .collect(),
            baseline: presets::baseline_settings(config, store),
            baseline_for: config.active_preset.clone(),
            dir: display_path(store.dir()),
        }
    }
}

type SettingsSlot = Rc<RefCell<Option<SettingsSession>>>;

#[derive(Clone, serde::Serialize)]
struct RuntimeChannelStatus {
    state: String,
    detail: String,
    updated_at_ms: u64,
}

impl RuntimeChannelStatus {
    fn checking(detail: &str) -> Self {
        Self {
            state: "checking".into(),
            detail: detail.into(),
            updated_at_ms: 0,
        }
    }

    fn update(&mut self, result: Result<String, String>) -> bool {
        let (state, detail) = match result {
            Ok(detail) => ("ready", detail),
            Err(detail) => ("error", detail),
        };
        if self.state == state && self.detail == detail {
            return false;
        }
        self.state = state.into();
        self.detail = detail;
        self.updated_at_ms = unix_time_ms();
        true
    }
}

#[derive(Clone, serde::Serialize)]
struct AdvancedRuntimeStatus {
    live_preview: RuntimeChannelStatus,
    durable_sync: RuntimeChannelStatus,
    settings_surface_mask: bool,
    thumbnail_renderer: bool,
}

impl AdvancedRuntimeStatus {
    fn new() -> Self {
        Self {
            live_preview: RuntimeChannelStatus::checking(
                "Waiting for Better Blur to accept the live SDF contract.",
            ),
            durable_sync: RuntimeChannelStatus::checking(
                "Waiting for the first durable compositor synchronization.",
            ),
            settings_surface_mask: false,
            thumbnail_renderer: sibling_binary_available("surfboard-thumbnailer"),
        }
    }

    fn begin_resync(&mut self) {
        self.live_preview = RuntimeChannelStatus::checking(
            "Revalidating the loaded effect's in-memory SDF contract.",
        );
        self.durable_sync = RuntimeChannelStatus::checking(
            "Rewriting KConfig and asking KWin to reconfigure Better Blur.",
        );
    }

    fn apply(&mut self, event: SurfaceStatusEvent) -> bool {
        match event.channel {
            SurfaceStatusChannel::LivePreview => self.live_preview.update(event.result),
            SurfaceStatusChannel::DurableSync => self.durable_sync.update(event.result),
        }
    }
}

enum SurfaceStatusChannel {
    LivePreview,
    DurableSync,
}

struct SurfaceStatusEvent {
    channel: SurfaceStatusChannel,
    result: Result<String, String>,
}

#[derive(Clone)]
struct SurfaceSyncRequest {
    settings: config::SurfaceSettings,
    docked: bool,
    /// The thumbnail popup's corner radius, for its kwinrc `pointed` row.
    popup_radius: f64,
}

impl SurfaceSyncRequest {
    fn from_config(config: &config::Config) -> Self {
        Self {
            settings: config.surfaces.clone(),
            docked: config.dock_mode.is_docked(),
            popup_radius: config.window_previews.corner_radius,
        }
    }
}

fn unix_time_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

fn sibling_binary_available(name: &str) -> bool {
    paths::helper(name).is_some()
}

/// Which build this actually is. Cheap to print and it settles an expensive class of
/// confusion: a `cargo build` leaves target/release untouched, so a release run can be
/// hours behind the source while the QML surfaces (loaded from the checkout) are
/// current — changes appear to have "not worked" when they never ran.
fn build_marker() -> String {
    // The running executable's own mtime, not a compile-time stamp: build.rs does not
    // re-run on every compile, so an env! stamp would report the wrong build. This is
    // read from /proc's view of the binary that is actually executing.
    let built = std::env::current_exe()
        .and_then(|path| path.metadata())
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|since| xdg::local_time("%m-%d %H:%M:%S", Some(since.as_secs() as i64)))
        .unwrap_or_else(|| "unknown".into());
    format!(
        "profile={} built={built}",
        if cfg!(debug_assertions) { "debug" } else { "release" },
    )
}

fn main() -> ExitCode {
    // Folder stacks' runtime for tools and tests (the dock starts it itself).
    // Before the UTF-8 argument list: stack folders may have any name.
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "--stacks") {
        return ExitCode::from(stack_runtime::cli(std::env::args_os().skip(2)) as u8);
    }
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--build") {
        println!("surfboard {}", build_marker());
        return ExitCode::SUCCESS;
    }

    // Headless client used by Dolphin's service menu and shell integrations.
    // The running dock owns validation and persistence through its D-Bus endpoint.
    if let Some(pos) = args.iter().position(|arg| arg == "--pin") {
        let targets = &args[pos + 1..];
        if targets.is_empty() {
            eprintln!("usage: surfboard --pin <path-or-uri>...");
            return ExitCode::FAILURE;
        }
        return match control::pin(targets) {
            Ok(result) => {
                for app_id in result.added_app_ids {
                    println!("pinned {app_id}");
                }
                for app_id in result.already_app_ids {
                    println!("already pinned {app_id}");
                }
                // The rest are pinned; a refusal still fails the command.
                for (target, reason) in &result.refused {
                    eprintln!("not pinned {target}: {reason}");
                }
                if result.refused.is_empty() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(error) => {
                eprintln!("pin failed: {error}");
                ExitCode::FAILURE
            }
        };
    }

    // Headless icon-resolution probe: `--resolve <app_id>...`
    if let Some(pos) = args.iter().position(|a| a == "--resolve") {
        let mut r = apps::Resolver::new();
        for id in &args[pos + 1..] {
            let t = wl::Task {
                uuid: String::new(),
                title: String::new(),
                app_id: id.clone(),
                pid: None,
                resource_name: String::new(),
                process: process::Identity::default(),
                active: false,
                minimized: false,
                fullscreen_above_dock: false,
                state: 0,
                desktops: Vec::new(),
                activities: Vec::new(),
                geometry: wl::WindowGeometry::default(),
            };
            let u = r.enrich(&t);
            let icon = u
                .icon
                .as_ref()
                .map(|s| format!("{} B data-uri", s.len()))
                .unwrap_or_else(|| "NONE".into());
            println!("{id} -> name={:?} icon={icon}", u.name);
        }
        return ExitCode::SUCCESS;
    }

    // Headless permission probe: no GTK window, just try to bind the manager.
    // Diagnostics: the system-ui family and tooltip text widths as Pango sets
    // them (src/tooltip_measure.rs), one JSON object per call.
    if let Some(pos) = args.iter().position(|a| a == "--measure-tooltip") {
        let widths: serde_json::Map<String, serde_json::Value> = args[pos + 1..]
            .iter()
            .map(|name| (name.clone(), serde_json::json!(tooltip_measure::text_width(name))))
            .collect();
        println!("{}", serde_json::json!({ "family": tooltip_measure::system_family(), "widths": widths }));
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--check-wm") {
        match wl::check() {
            Ok((ver, tasks, desktops)) => {
                println!(
                    "OK: bound org_kde_plasma_window_management v{ver}, {} task-list windows",
                    tasks.len()
                );
                println!("  virtual desktops: {}", desktops.len());
                for d in &desktops {
                    println!(
                        "    id={:?} name={:?} position={} current={}",
                        d.id, d.name, d.position, d.current
                    );
                }
                for task in tasks {
                    println!("  uuid={}", task.uuid);
                    println!("    app_id={:?}", task.app_id);
                    println!("    title={:?}", task.title);
                    println!("    pid={:?}", task.pid);
                    println!("    resource_name={:?}", task.resource_name);
                    println!("    process_name={:?}", task.process.name);
                    println!("    executable={:?}", task.process.executable);
                    println!("    command={:?}", task.process.command);
                    println!("    cgroup={:?}", task.process.cgroup);
                    println!("    active={} minimized={}", task.active, task.minimized);
                    println!("    state={:#x} desktops={:?}", task.state, task.desktops);
                }
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("FAIL: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    // Headless MPRIS watcher: print a line per snapshot as players come, go,
    // and change state. Ctrl-C to stop.
    if args.iter().any(|a| a == "--watch-mpris") {
        let Some(conn) = mpris::connect() else {
            return ExitCode::FAILURE;
        };
        let (tx, rx) = async_channel::unbounded::<Vec<mpris::Player>>();
        mpris::spawn(conn, tx);
        while let Ok(players) = rx.recv_blocking() {
            let line: Vec<String> = players
                .iter()
                .map(|p| format!("{} [{}] pid={:?}", p.bus_name, p.status, p.pid))
                .collect();
            println!(
                "snapshot: {}",
                if line.is_empty() {
                    "(none)".into()
                } else {
                    line.join(" | ")
                }
            );
        }
        return ExitCode::SUCCESS;
    }

    // Headless Places watcher: print a line per change signal. Ctrl-C to stop.
    if args.iter().any(|a| a == "--watch-places") {
        rt::run(|| {
            let guards = places::watch(|| {
                println!("changed: {} place(s)", places::snapshot().len());
            });
            // Watched until Ctrl-C ends the process.
            std::mem::forget(guards);
            println!("watching {:?} + mounts", places::xbel_path());
            println!("initial: {} place(s)", places::snapshot().len());
        });
        return ExitCode::SUCCESS;
    }

    // Headless Places probe: parsed xbel entries + live mounts, grouped.
    if args.iter().any(|a| a == "--dump-settings-snapshot") {
        // Headless settings-page debugging: emit the exact snapshot payload
        // the host would push, from the real on-disk config.
        let config = config::load();
        println!(
            "{}",
            settings_snapshot_json(
                1,
                &config,
                &AdvancedRuntimeStatus::new(),
                &PresetView::build(&config, &mut presets::Store::open()),
            )
        );
        return ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "--check-places") {
        let places = places::snapshot();
        println!(
            "OK: {} place(s) from {:?} + mounts",
            places.len(),
            places::xbel_path()
        );
        for p in &places {
            println!(
                "  [{}] {:?} icon={:?} uri={}",
                p.group, p.label, p.icon, p.uri
            );
        }
        return ExitCode::SUCCESS;
    }

    // Preset-file probe: with a path, decode it and report what would be
    // imported; without one, encode the live settings the way Export would.
    // Together they are a headless round trip: --check-preset > f && --check-preset f
    if let Some(pos) = args.iter().position(|a| a == "--check-preset") {
        let config = config::load();
        match args.get(pos + 1) {
            None => print!(
                "{}",
                preset_file::encode(
                    config.active_preset.as_deref().unwrap_or("Current settings"),
                    &config.dock_settings(),
                )
            ),
            Some(path) => match std::fs::read_to_string(path) {
                Err(error) => println!("unreadable: {error}"),
                Ok(raw) => match preset_file::decode(&raw) {
                    Err(message) => println!("rejected: {message}"),
                    Ok(imported) => {
                        let source = if imported.name.trim().is_empty() {
                            preset_name_from_path(std::path::Path::new(path))
                        } else {
                            imported.name.clone()
                        };
                        println!(
                            "accepted: name={:?} -> would save as {:?}\n  icon_size={} zoom={} mode={:?}",
                            imported.name,
                            presets::Store::open().unique_name(&source),
                            imported.settings.layout.icon_size,
                            imported.settings.layout.max_zoom,
                            imported.settings.dock_mode,
                        );
                        println!(
                            "  round trip stable: {}",
                            preset_file::decode(&preset_file::encode(&source, &imported.settings))
                                .map(|again| again.settings == imported.settings)
                                .unwrap_or(false)
                        );
                    }
                },
            },
        }
        return ExitCode::SUCCESS;
    }

    // Portal file-chooser probe: exercises the D-Bus round trip preset
    // import/export rides on without starting a dock.
    // Example: --check-portal save Night.surfboard.json | --check-portal open
    if let Some(pos) = args.iter().position(|a| a == "--check-portal") {
        let mode = args.get(pos + 1).map(String::as_str).unwrap_or("open");
        let request = if mode == "save" {
            portal::Request::Save {
                title: "Export preset".into(),
                suggested: args
                    .get(pos + 2)
                    .cloned()
                    .unwrap_or_else(|| "Preset.surfboard.json".into()),
            }
        } else {
            portal::Request::Open {
                title: "Import preset".into(),
            }
        };
        match portal::choose_file(request).recv_blocking() {
            Ok(portal::Outcome::Picked(path)) => println!("picked {path:?}"),
            Ok(portal::Outcome::Cancelled) => println!("cancelled"),
            Ok(portal::Outcome::Failed(message)) => println!("failed: {message}"),
            Err(error) => println!("channel closed: {error}"),
        }
        return ExitCode::SUCCESS;
    }

    // Headless Recent Files probe: the same guarded, exact-first query the
    // app menu uses. Example: --check-recents org.kde.dolphin org.kde.gwenview
    if let Some(pos) = args.iter().position(|a| a == "--check-recents") {
        let app_ids = &args[pos + 1..];
        if app_ids.is_empty() {
            eprintln!("usage: surfboard --check-recents <app_id>...");
            return ExitCode::FAILURE;
        }
        match recents::check(app_ids, config::RECENT_FILES_LIMIT_MAX) {
            Ok(groups) => {
                for (app_id, items) in groups {
                    println!("{app_id}: {} recent item(s)", items.len());
                    for item in items {
                        println!("  {:?} icon={:?} uri={}", item.label, item.icon, item.uri);
                    }
                }
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("FAIL: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    // Headless MPRIS probe: list live players + the fields the menu matches on.
    if args.iter().any(|a| a == "--check-mpris") {
        match mpris::check() {
            Ok(players) => {
                println!("OK: {} MPRIS player(s)", players.len());
                for p in players {
                    println!("  {}", p.bus_name);
                    println!(
                        "    identity={:?} desktop_entry={:?} pid={:?}",
                        p.identity, p.desktop_entry, p.pid
                    );
                    println!(
                        "    status={:?} control={} play={} pause={} stop={} prev={} next={}",
                        p.status,
                        p.can_control,
                        p.can_play,
                        p.can_pause,
                        p.can_stop,
                        p.can_go_previous,
                        p.can_go_next
                    );
                }
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("FAIL: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    // One dock per session, as GApplication's unique name made it: a second
    // start finds the name taken and leaves (docs/gtk-free-host.md).
    if !own_app_name() {
        return ExitCode::SUCCESS;
    }
    rt::run(build_dock);
    ExitCode::SUCCESS
}

/// Own `dock.surfboard.app` on the session bus for the process's life;
/// false when another instance holds it. Without a session bus the dock
/// still starts, as GApplication's did.
fn own_app_name() -> bool {
    let Some(bus) = notify::session_bus() else {
        return true;
    };
    use zbus::fdo::{RequestNameFlags, RequestNameReply};
    match zbus::block_on(bus.request_name_with_flags(APP_ID, RequestNameFlags::DoNotQueue.into())) {
        Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => true,
        Ok(_) | Err(zbus::Error::NameTaken) => false,
        Err(error) => {
            eprintln!("[dock] could not own {APP_ID}: {error}");
            true
        }
    }
}

fn build_dock() {
    eprintln!("[dock] {}", build_marker());
    // fontconfig's system-ui, ready before the dock asks (setSystemFont).
    tooltip_measure::warm_up();

    // The QML dock or surfboard-rs (src/dock_frontend.rs). surfboard-rs draws
    // the plate and tooltip itself: their slots below stay empty, and every
    // `surface_send` to them is skipped (docs/rust-frontend.md).
    let frontend = dock_frontend::DockFrontend::from_env();
    if frontend == dock_frontend::DockFrontend::Rust {
        eprintln!("[dock] frontend: surfboard-rs; it draws its own plate and tooltip");
    }
    // The frosted plate is a SEPARATE process so it has its own executable name
    // (KWin class "surfboard-plate") that better-blur-dx force-blurs, while
    // this process ("surfboard") is excluded. It takes size/zone on stdin.
    let plate = spawn_frontend_helper(frontend, dock_frontend::PLATE, true);
    // Tooltips live in their own process/class so compositor blur policy and
    // per-window color/radius overrides are independent from the dock plate.
    let tooltip = spawn_frontend_helper(frontend, dock_frontend::TOOLTIP, false);
    // App/URI/action launches go through the KIO companion so systemd owns the
    // launched processes (never dock children); warm it so the first launch is
    // a pipe write, not a spawn.
    launcher::warm_up();
    // The plate emits "PLATE_MAPPED" on stdout once its surface is really on
    // screen; read below so the dock surface maps above it (ZPR-25).
    let plate_stdout = plate.borrow_mut().as_mut().and_then(|c| c.stdout.take());

    // Restore the persisted dock float mode (ZPR-9). Tell the plate NOW — before its
    // first size — so it presents flush/docked without a floating flash; the frontend
    // is told on Ready.
    let config = Rc::new(RefCell::new(config::load()));
    let settings_revision = Rc::new(Cell::new(1u64));
    surface_send(&plate, &format!("mode {}", config.borrow().dock_mode));
    sync_surface_helpers(&plate, &tooltip, &config.borrow().surfaces);
    sync_layout_helper(&plate, &config.borrow().layout);
    // KConfig and D-Bus process launches must never stall GTK while a settings
    // slider is moving. One worker drains queued snapshots before every write,
    // preserving order while naturally coalescing bursts to the newest shape.
    let (surface_status_tx, surface_status_rx) = async_channel::unbounded::<SurfaceStatusEvent>();
    let (surface_sync_tx, surface_sync_rx) = async_channel::unbounded::<SurfaceSyncRequest>();
    {
        let surface_status_tx = surface_status_tx.clone();
        std::thread::spawn(move || {
            while let Ok(mut request) = surface_sync_rx.recv_blocking() {
                while let Ok(newer) = surface_sync_rx.try_recv() {
                    request = newer;
                }
                let result = sync_better_blur_settings(&request.settings, request.docked, request.popup_radius).map(|_| {
                    "KConfig matches the canonical surfaces and KWin accepted the effect reconfigure."
                        .into()
                });
                if let Err(error) = &result {
                    eprintln!("[surfaces] Better Blur sync failed: {error}");
                }
                let _ = surface_status_tx.send_blocking(SurfaceStatusEvent {
                    channel: SurfaceStatusChannel::DurableSync,
                    result,
                });
            }
        });
    }
    // Frame-grade in-memory SDF preview. This is a persistent D-Bus connection
    // to the loaded effect, not a KConfig write or helper process per update.
    let (surface_preview_tx, surface_preview_rx) =
        async_channel::unbounded::<config::SurfaceSettings>();
    let plate_blur = plate_blur::PlateBlur::spawn();
    // The thumbnail popup's blur shape follows its own settings as well as the
    // plate's, so the main loop publishes it (PopupStyle), not the worker.
    let popup_blur = plate_blur.clone();
    {
        let surface_status_tx = surface_status_tx.clone();
        std::thread::spawn(move || {
            run_better_blur_preview_worker(surface_preview_rx, surface_status_tx, plate_blur)
        });
    }
    let _ = surface_sync_tx.try_send(SurfaceSyncRequest::from_config(&config.borrow()));
    let _ = surface_preview_tx.try_send(config.borrow().surfaces.clone());

    // The dock surface: the QML dock in its own Quickshell process
    // (src/dock_qml.rs, docs/qml-dock-port.md), or surfboard-rs. Everything
    // that talks to it goes through DockView.
    let webview = DockView::new(frontend);

    // one Wayland connection, shared: dispatched on the wl thread, requests
    // (activate/close) sent from this thread. None if not on Wayland.
    let conn = Connection::connect_to_env().ok();
    let advanced_status = Rc::new(RefCell::new(AdvancedRuntimeStatus::new()));
    let proxies: ProxyMap = Rc::new(RefCell::new(HashMap::new()));
    let last_json: Rc<RefCell<String>> = Rc::new(RefCell::new("[]".into()));
    let last_desktops_json: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
    // MPRIS (slice 3): one session-bus connection shared by the watcher thread
    // and menu-verb dispatch; the last player-list JSON is resent on Ready
    // (change-only pushes are lost if they land before window.__dock exists).
    let mpris_conn = mpris::connect();
    let last_players_json: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
    // Running activities for Show in Activities (src/activities.rs), resent on Ready.
    let last_activities_json: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
    // Places/Devices (slice 4): global list, change-driven (xbel file monitor +
    // mount signals), resent on Ready like desktops/players.
    let last_places_json: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));
    // Recent Files (slice 5): unlike global providers, this is queried lazily
    // for the app whose menu is opening. A worker owns D-Bus/SQLite/cache state.
    let (recent_request_tx, recent_request_rx) = async_channel::unbounded::<recents::Request>();
    let (recent_response_tx, recent_response_rx) = async_channel::unbounded::<recents::Response>();
    recents::spawn(recent_request_rx, recent_response_tx);
    {
        let webview = webview.clone();
        rt::spawn(async move {
            while let Ok(response) = recent_response_rx.recv().await {
                push_recent_files_result(&webview, &response);
            }
        });
    }
    let last_tasks: Rc<RefCell<Vec<wl::Task>>> = Rc::new(RefCell::new(Vec::new()));
    // app_ids of the last task snapshot (to reship meta on a frontend reload) and
    // the set of app_ids whose name+icon the frontend already holds. Icons are
    // shipped ONCE per app_id via setAppMeta, kept off the per-window hot path.
    let last_ids: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let sent_meta: Rc<RefCell<HashSet<String>>> = Rc::new(RefCell::new(HashSet::new()));
    let resolver = Rc::new(RefCell::new(apps::Resolver::new()));
    let pins: Rc<RefCell<Vec<Pin>>> =
        Rc::new(RefCell::new(default_pins::load(&config.borrow().stacks.new_pins)));
    // D-Bus methods run off-thread, but pin storage and the dock surface's
    // channel stay on the GTK thread. Requests cross this channel and receive a synchronous reply.
    let (control_tx, control_rx) = async_channel::unbounded::<control::PinRequest>();
    {
        let webview = webview.clone();
        let resolver = resolver.clone();
        let pins = pins.clone();
        let last_tasks = last_tasks.clone();
        let last_json = last_json.clone();
        let config = config.clone();
        rt::spawn(async move {
            while let Ok(request) = control_rx.recv().await {
                let result = {
                    let mut current = pins.borrow_mut();
                    let defaults = config.borrow().stacks.new_pins.clone();
                    if request.partial {
                        pinning::pin_available(&request.targets, &mut current, None, &defaults)
                    } else {
                        pinning::pin_targets(&request.targets, &mut current, None, &defaults)
                            .map(|batch| (batch, Vec::new()))
                    }
                };
                // `surfboard --pin`, as Dolphin's Add to Dock runs it, has no
                // terminal to print to: refusals are named as a drop's are.
                if request.partial {
                    match &result {
                        Ok((_, refused)) if !refused.is_empty() => {
                            notify::action_error(pinning::REFUSED, &pinning::refusal_notice(refused))
                        }
                        Err(error) => notify::action_error(pinning::REFUSED, &error.notice()),
                        Ok(_) => {}
                    }
                }
                if result.as_ref().is_ok_and(|(batch, _)| batch.changed()) {
                    send_pin_state(
                        &webview,
                        &mut resolver.borrow_mut(),
                        &pins.borrow(),
                        &last_tasks.borrow(),
                        &last_json,
                        false,
                    );
                }
                // An app already pinned flashes, as from a stack's Add to Dock.
                if let Ok((batch, _)) = &result {
                    if !batch.already_app_ids.is_empty() {
                        send_pin_result(&webview, &batch.already_app_ids);
                    }
                }
                request.respond(result.map_err(|error| error.to_string()));
            }
        });
    }
    control::serve(control_tx);
    // The RESIDENT context-menu helper (Qt/Kvantum init is ~600ms, paid once at
    // startup; each right-click is then a pipe write) + the token of the menu
    // currently on screen, cleared when the helper reports that menu's result.
    // Stale reports from superseded menus carry old tokens, so they neither
    // clear this nor act in the frontend (its own token guard drops them).
    let menu_helper: Rc<RefCell<Option<std::process::Child>>> = Rc::new(RefCell::new(None));
    let menu_open: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    ensure_menu_helper(&webview, &menu_helper, &menu_open);
    // The native edit dialog (rename / change icon, docs/unified-dialog.md).
    // Unlike the menu it is NOT spawned here: Qt/Kvantum init (~600ms) is
    // wasted on a session that never renames a pin, so the first EditPin pays
    // it lazily; the helper leaves on its own 20 s after its last dialog
    // closes (its card and full-screen dim are heavy) and the next dialog
    // starts it again. `dialog_open`
    // carries the flow (which pin, or which preset payload) alongside the token
    // because results never reach the frontend — the host validates and
    // persists them itself. It is separate from `DialogHost` below because the
    // visibility manager reads it to hold the dock open.
    let dialog_open: Rc<RefCell<Option<DialogFlow>>> = Rc::new(RefCell::new(None));
    // the currently-open thumbnail popup helper (docs/thumbnail-popup.md): same
    // one-at-a-time + generation scheme as the menu, but the session keeps the
    // child's stdin open (replacement specs) and streams NDJSON events back.
    let thumb_session: ThumbSession = Rc::new(RefCell::new(None));
    let thumb_gen: Rc<Cell<u64>> = Rc::new(Cell::new(0));
    let popup_style = Rc::new(PopupStyle::new(thumb_session.clone(), popup_blur, &config.borrow()));
    let stack_open = Rc::new(Cell::new(false));
    let stacks = {
        let view = webview.clone();
        let resolver = resolver.clone();
        let pins = pins.clone();
        let last_tasks = last_tasks.clone();
        let last_json = last_json.clone();
        let config = config.clone();
        stacks::Stacks::new(&webview, stack_open.clone(), move |uris| {
            let at = pinning::menu_position(&pins.borrow());
            let defaults = config.borrow().stacks.new_pins.clone();
            let result = pin_external(
                &view,
                &resolver,
                &pins,
                &last_tasks.borrow(),
                &last_json,
                &defaults,
                uris,
                at,
            );
            match result {
                Ok(result) => send_pin_result(&view, &result.already_app_ids),
                Err(error) => {
                    eprintln!("[stack-pin] {error}");
                    notify::action_error(pinning::REFUSED, &error.notice());
                }
            }
        })
    };
    // Minimize-geometry: the invisible anchor surface (published by the wl thread)
    // used as the panel reference and the frontend's resting icon rects keyed by
    // window uuid, so custom-matched windows target their owning pin's icon.
    let anchor: Rc<RefCell<Option<WlSurface>>> = Rc::new(RefCell::new(None));
    let min_geoms: Rc<RefCell<HashMap<String, (i32, i32, i32, i32)>>> =
        Rc::new(RefCell::new(HashMap::new()));
    // The dock surface's size (from Layout) and its input rect's (from Input):
    // the edge strip's hole and the hover silhouette are computed from them.
    let icon_size: Rc<Cell<(i32, i32)>> = Rc::new(Cell::new((0, 0)));
    let last_input: Rc<Cell<(i32, i32)>> = Rc::new(Cell::new((0, 0)));
    // Stacked once the plate has mapped (or there is no plate to wait for). The
    // surface maps its window only then, so map order puts it above the plate
    // on the shared Top layer (ZPR-25), and it holds its startup reveal until.
    // Later re-maps of either surface (an output gone) map the icons again
    // (src/icon_stacking.rs).
    let icon_stacking = Rc::new(RefCell::new(icon_stacking::IconStacking::default()));
    // The Settings process while Settings is open (src/settings_view.rs).
    let settings_session: SettingsSlot = Rc::new(RefCell::new(None));
    // The preset store scans its directory lazily and only the Settings window
    // ever asks it anything, so a session that never opens Settings does no
    // preset I/O. It re-scans whenever that window opens, which is what keeps
    // files added or removed outside the app from going stale.
    let preset_store = Rc::new(RefCell::new(presets::Store::open()));
    // Both pages open dialogs (pin edits from the dock, preset imports from
    // Settings), so the helper and the state its flows validate against live in
    // one handle both script-message closures clone.
    let dialog_host = DialogHost::new(
        dialog_open.clone(),
        preset_store.clone(),
        webview.clone(),
        pins.clone(),
        resolver.clone(),
        last_tasks.clone(),
        last_json.clone(),
        config.clone(),
        settings_session.clone(),
        settings_revision.clone(),
    );
    let visibility_settings = config.borrow().behavior.visibility.clone();
    let edge = create_edge_trigger(&visibility_settings);
    launcher::set_activation_surface(Some(edge.clone()));
    let visibility_manager = DockVisibilityManager::new(
        config.clone(),
        webview.clone(),
        edge.clone(),
        plate.clone(),
        tooltip.clone(),
        last_tasks.clone(),
        icon_size.clone(),
        last_input.clone(),
        menu_open.clone(),
        thumb_session.clone(),
        stack_open.clone(),
        dialog_open.clone(),
        settings_session.clone(),
    );
    {
        // What GTK's controllers on the strip reported (src/edge.rs). A drag
        // never produces pointer crossings, so dwell at the strip reveals the
        // dock through the drag events; the surface reports a drag over
        // itself (`surfacedrag`). A strip whose output went away (a VT
        // switch) is made anew inside src/edge.rs; the host carries on.
        let manager = visibility_manager.clone();
        edge.connect(move |event| match event {
            edge::Event::Enter(x, y) => manager.edge_enter(x, y),
            edge::Event::Motion(x, y) => manager.edge_motion(x, y),
            edge::Event::Leave => manager.edge_leave(),
            edge::Event::DragEnter(x, y) => manager.drag_strip_enter(x, y),
            edge::Event::DragLeave => manager.drag_strip_leave(),
            edge::Event::Resize => manager.sync_edge_input(),
            // The compositor went away (it crashed or restarted). Fail, as
            // the GTK host did when GDK lost its display: the service then
            // restarts the host and every helper on the next compositor.
            // Carrying on left the QML dock respawning without its plate.
            edge::Event::Lost => {
                eprintln!("[dock] the compositor is gone; exiting so the service restarts");
                std::process::exit(1);
            }
        });
    }
    {
        // Normally invisible; paints itself while span/sensitivity are being
        // tuned in settings so the user can see the geometry they are editing.
        let manager = visibility_manager.clone();
        edge.set_painter(move || {
            let alpha = manager.edge_hint_alpha();
            // The backing surface also has room for temporary reveal
            // capture. The settings hint shows only the configured strip.
            let height = manager.0.config.borrow().behavior.visibility.edge_sensitivity_px as i32;
            (alpha > 0.0).then_some(edge::Hint { alpha, height })
        });
    }
    {
        let manager = visibility_manager.clone();
        edge.add_tick_callback(move || {
            manager.sync_edge_input();
            false
        });
    }
    visibility_manager.apply_settings();
    // Hideable modes cold-start hidden: dodge has no window geometry yet (a
    // maximized window would flash the dock's top edge before the first
    // snapshot verdict), and auto-hide's resting state is hidden anyway. The
    // first snapshot — or the settle fallback — reconciles to the true state.
    if config.borrow().behavior.visibility.can_hide() {
        visibility_manager.set_hidden(true);
        visibility_manager.arm_settle_fallback();
    }
    {
        let advanced_status = advanced_status.clone();
        let settings_session = settings_session.clone();
        rt::spawn(async move {
            while let Ok(event) = surface_status_rx.recv().await {
                if !advanced_status.borrow_mut().apply(event) {
                    continue;
                }
                if let Some(session) = settings_session.borrow().as_ref() {
                    push_advanced_status(&session.webview, &advanced_status.borrow());
                }
            }
        });
    }

    // Dock surface -> host
    {
        let proxies = proxies.clone();
        let last_json = last_json.clone();
        let last_desktops_json = last_desktops_json.clone();
        let last_tasks = last_tasks.clone();
        let last_ids = last_ids.clone();
        let sent_meta = sent_meta.clone();
        let conn = conn.clone();
        let webview = webview.clone();
        let resolver = resolver.clone();
        let pins = pins.clone();
        let plate = plate.clone();
        let tooltip = tooltip.clone();
        let menu_helper = menu_helper.clone();
        let menu_open = menu_open.clone();
        let dialog_host = dialog_host.clone();
        let preset_store = preset_store.clone();
        let thumb_session = thumb_session.clone();
        let popup_style = popup_style.clone();
        let thumb_gen = thumb_gen.clone();
        let stacks = stacks.clone();
        let anchor = anchor.clone();
        let min_geoms = min_geoms.clone();
        let icon_size = icon_size.clone();
        let config = config.clone();
        let settings_revision = settings_revision.clone();
        let settings_session = settings_session.clone();
        let advanced_status = advanced_status.clone();
        let surface_sync_tx = surface_sync_tx.clone();
        let surface_preview_tx = surface_preview_tx.clone();
        let mpris_conn = mpris_conn.clone();
        let last_players_json = last_players_json.clone();
        let last_activities_json = last_activities_json.clone();
        let last_places_json = last_places_json.clone();
        let recent_request_tx = recent_request_tx.clone();
        let visibility_manager = visibility_manager.clone();
        let icon_stacking = icon_stacking.clone();
        let dock_surface = webview.clone();
        let startup_rescue_noted = Rc::new(Cell::new(false));
        let on_dock_message: Rc<dyn Fn(&str)> = Rc::new(move |raw: &str| {
            let raw = raw.to_string();
            let Some(cmd) = bridge::parse(&raw) else {
                return;
            };
            match &cmd {
                bridge::Command::StartupDone => {
                    visibility_manager.set_startup_settled();
                }
                bridge::Command::StartupRevealStarted => {
                    visibility_manager.set_startup_reveal_active();
                }
                bridge::Command::StartupRevealDone => {
                    visibility_manager.set_startup_complete();
                }
                bridge::Command::RevealReady { generation } => {
                    visibility_manager.request_plate_reveal(*generation);
                }
                bridge::Command::RevealFinished { generation } => {
                    visibility_manager.finish_visibility_reveal(*generation);
                }
                bridge::Command::SlideProgress {
                    generation,
                    p,
                    travel,
                } => {
                    visibility_manager.relay_slide_progress(*generation, *p, *travel);
                }
                bridge::Command::HideFinished { generation } => {
                    visibility_manager.finish_visibility_hide(*generation);
                }
                bridge::Command::StartupRescued { reason, gate } => {
                    // Failure only (docs/qml-dock-port.md, "Startup rescue"):
                    // the journal gets the gate, the user one toast a run.
                    eprintln!("[startup] warning: the dock's icons were stuck ({reason}) and were rescued; {gate}");
                    if !startup_rescue_noted.replace(true) {
                        notify::background_error(
                            "The Dock recovered from a stall",
                            &format!(
                                "Its icons did not appear ({}), so Surfboard brought them back. \
                                 Details: journalctl --user -u surfboard",
                                startup_rescue_reason(reason)
                            ),
                        );
                    }
                }
                bridge::Command::Ready => {
                    // A frontend reload cannot preserve an in-progress pointer
                    // reorder. Release any lease left by the old page before the
                    // new page publishes its state.
                    visibility_manager.set_reorder_drag_active(false);
                    // frontend (re)loaded -> it has forgotten all meta; reship it.
                    // It has also forgotten any open thumbnail popup: reap it so a
                    // reload can't leave an orphaned surface up.
                    dismiss_thumbs(&thumb_session, &thumb_gen);
                    stacks.close();
                    sent_meta.borrow_mut().clear();
                    send_app_meta(
                        &webview,
                        &mut resolver.borrow_mut(),
                        &mut sent_meta.borrow_mut(),
                        &last_ids.borrow(),
                    );
                    send_pin_state(
                        &webview,
                        &mut resolver.borrow_mut(),
                        &pins.borrow(),
                        &last_tasks.borrow(),
                        &last_json,
                        true,
                    );
                    send_dock_mode(&webview, config.borrow().dock_mode);
                    push_recent_files_config(&webview, &config.borrow().recent_files);
                    push_menu_settings(&webview, &config.borrow().menus);
                    push_stack_defaults(&webview, &config.borrow().stacks.new_pins);
                    push_thumbs_config(&webview, &config.borrow());
                    push_surface_settings(&webview, &config.borrow().surfaces);
                    push_system_font(&webview);
                    push_layout_settings(&webview, &config.borrow().layout);
                    push_behavior_settings(&webview, &config.borrow().behavior);
                    // A new surface maps its own window on setIconsStacked.
                    icon_stacking.borrow_mut().dock_restarted();
                    if icon_stacking.borrow().stacked() {
                        push_icons_stacked(&webview);
                    }
                    visibility_manager.sync_frontend();
                    if let Some(ms) = std::env::var("SURFBOARD_SLIDE_STALL_MS")
                        .ok()
                        .and_then(|v| v.parse::<u32>().ok())
                    {
                        webview.call("setSlideStall", &ms.to_string());
                    }
                    if reveal_debug_enabled() {
                        webview.call("setRevealDebug", "true");
                    }
                    let desktops_json = last_desktops_json.borrow();
                    if !desktops_json.is_empty() {
                        push_desktops(&webview, &desktops_json);
                    }
                    let players_json = last_players_json.borrow();
                    if !players_json.is_empty() {
                        push_players(&webview, &players_json);
                    }
                    let activities_json = last_activities_json.borrow();
                    if !activities_json.is_empty() {
                        push_activities(&webview, &activities_json);
                    }
                    let places_json = last_places_json.borrow();
                    if !places_json.is_empty() {
                        push_places(&webview, &places_json);
                    }
                }
                bridge::Command::Mpris { player, verb } => {
                    dismiss_native_menu(&menu_helper);
                    mpris::dispatch(mpris_conn.as_ref(), player, verb);
                }
                bridge::Command::OpenUri { app_id, uri } => {
                    dismiss_native_menu(&menu_helper);
                    launcher::open_uri(app_id, uri);
                }
                bridge::Command::RecentFiles {
                    request_id,
                    app_id,
                } => {
                    let recent = &config.borrow().recent_files;
                    if !recent.enabled_for(app_id) || !recents::supports_app(app_id) {
                        push_recent_files_result(
                            &webview,
                            &recents::Response {
                                request_id: request_id.clone(),
                                app_id: app_id.clone(),
                                items: Vec::new(),
                            },
                        );
                    } else if recent_request_tx
                        .try_send(recents::Request {
                            request_id: request_id.clone(),
                            app_id: app_id.clone(),
                            limit: recent.limit,
                        })
                        .is_err()
                    {
                        push_recent_files_result(
                            &webview,
                            &recents::Response {
                                request_id: request_id.clone(),
                                app_id: app_id.clone(),
                                items: Vec::new(),
                            },
                        );
                    }
                }
                bridge::Command::SetRecentsEnabled { enabled } => {
                    config.borrow_mut().recent_files.enabled = *enabled;
                    config::save(&config.borrow());
                    push_recent_files_config(&webview, &config.borrow().recent_files);
                    settings_changed(&settings_session, &settings_revision, &config.borrow());
                }
                bridge::Command::SetThumbsSingle { enabled } => {
                    config.borrow_mut().thumb_single_window = *enabled;
                    config::save(&config.borrow());
                    push_thumbs_config(&webview, &config.borrow());
                    settings_changed(&settings_session, &settings_revision, &config.borrow());
                }
                bridge::Command::SetBehaviorSettings { settings } => {
                    apply_behavior_settings(
                        settings.clone(),
                        &config,
                        &webview,
                        &settings_session,
                        &settings_revision,
                        &visibility_manager,
                    );
                    persist_behavior_settings(&config);
                }
                bridge::Command::SetRecentsLimit { limit } => {
                    {
                        let mut config = config.borrow_mut();
                        config.recent_files.limit = *limit;
                        config.recent_files.normalize();
                    }
                    config::save(&config.borrow());
                    push_recent_files_config(&webview, &config.borrow().recent_files);
                    settings_changed(&settings_session, &settings_revision, &config.borrow());
                }
                bridge::Command::Layout { w, h, zone, margin } => {
                    // The surface's size (max zoom); the plate reserves the space.
                    let (iw, ih) = ((*w as i32).max(1), (*h as i32).max(1));
                    icon_size.set((iw, ih));
                    surface_send(&plate, &format!("margin {}", margin.round() as i32));
                    let zone = *zone as i32;
                    surface_send(&plate, &format!("zone {zone}"));
                    visibility_manager.set_raw_zone(zone);
                }
                bridge::Command::Plate { w, h, snap } => {
                    surface_send(
                        &plate,
                        &format!("size {} {} {}", *w as i32, *h as i32, u8::from(*snap)),
                    );
                    visibility_manager.set_plate_size(*w as i32, *h as i32);
                }
                bridge::Command::Input { w, h } => {
                    let (iw, ih) = (*w as i32, *h as i32);
                    visibility_manager.update_icon_input(iw, ih);
                }
                bridge::Command::ReorderDrag { on } => {
                    visibility_manager.set_reorder_drag_active(*on);
                }
                bridge::Command::SurfaceLost => {
                    // Failure only: an output went away under the dock.
                    // Without a plate helper the dock maps itself again.
                    let after = if frontend.spawns(dock_frontend::PLATE) {
                        "; it maps again above the plate"
                    } else {
                        ""
                    };
                    eprintln!(
                        "[dock] warning: the icon window lost its surface (its output went away?){after}"
                    );
                    visibility_manager.icon_surface_lost();
                    let action = icon_stacking.borrow_mut().icons_lost();
                    apply_icon_stacking(&webview, &icon_stacking, action);
                }
                bridge::Command::SurfacePointer { inside, x, y } => {
                    visibility_manager.surface_pointer(*inside, *x, *y);
                }
                bridge::Command::SurfaceDrag { inside } => {
                    visibility_manager.surface_drag(*inside);
                }
                bridge::Command::Tooltip {
                    visible,
                    cx,
                    w,
                    h,
                    bottom,
                    name,
                } => {
                    let encoded_name = BASE64_STANDARD.encode(name.as_bytes());
                    surface_send(
                        &tooltip,
                        &format!(
                            "tooltip {} {} {} {} {} {}",
                            // An open stack does not hide tooltips wholesale:
                            // the frontend drops only those overlapping its zone.
                            if *visible
                                && !visibility_manager.hidden()
                                && config.borrow().behavior.tooltip_enabled
                            {
                                1
                            } else {
                                0
                            },
                            cx.round() as i32,
                            w.round().max(1.0) as i32,
                            h.round().max(1.0) as i32,
                            bottom.round().max(0.0) as i32,
                            encoded_name
                        ),
                    );
                }
                bridge::Command::Menu { spec } => {
                    let mut spec = menu_spec_with_tooltip_geometry(spec, &config.borrow());
                    launcher::name_file_manager_in_menu(&mut spec, || file_manager_name(&resolver));
                    show_native_menu(&webview, &spec, &menu_helper, &menu_open)
                }
                bridge::Command::MenuAnchor { token, offset_x } => {
                    if config.borrow().menus.arrows
                        && offset_x.is_finite()
                        && menu_open.borrow().as_deref() == Some(token.as_str())
                    {
                        use std::io::Write;
                        if let Some(stdin) = menu_helper
                            .borrow_mut()
                            .as_mut()
                            .and_then(|child| child.stdin.as_mut())
                        {
                            let request = serde_json::json!({
                                "op": "anchor", "token": token, "arrowOffsetX": offset_x,
                            });
                            let _ = writeln!(stdin, "{request}").and_then(|_| stdin.flush());
                        }
                    }
                }
                bridge::Command::CloseMenu => {
                    dismiss_native_menu(&menu_helper);
                }
                bridge::Command::Thumbs { spec } => {
                    // The frontend closes a showing stack before asking, so
                    // a request that still finds one showing is stale.
                    if stacks.showing() { return; }
                    let spec = thumbs_spec(spec, &config.borrow());
                    show_thumbs(&webview, visibility_manager.dock_surface(), &spec, &thumb_session, &thumb_gen)
                }
                bridge::Command::UpdateThumbs { spec } => {
                    let spec = thumbs_spec(spec, &config.borrow());
                    update_thumbs(&thumb_session, &spec);
                }
                bridge::Command::ThumbAnchor { offset_x } => {
                    update_thumb_anchor(&thumb_session, *offset_x);
                }
                bridge::Command::CloseThumbs => {
                    dismiss_thumbs(&thumb_session, &thumb_gen);
                }
                bridge::Command::Stack { id, offset_x, bottom } => {
                    if let Some(pin) = pins.borrow().iter().find(|p| p.id == *id && p.folder_path().is_some()) {
                        dismiss_thumbs(&thumb_session, &thumb_gen);
                        surface_send(&tooltip, "tooltip 0 0 1 1 0 _");
                        // Named as the dock names that app (a renamed file manager too).
                        let file_manager = file_manager_name(&resolver);
                        stacks.toggle_at(
                            pin,
                            visibility_manager.dock_surface(),
                            *offset_x,
                            *bottom,
                            &config.borrow(),
                            file_manager.as_deref(),
                        );
                    }
                }
                bridge::Command::StackAnchor { id, offset_x } => stacks.anchor(id, *offset_x),
                bridge::Command::CloseStack => stacks.close(),
                bridge::Command::StackHelper { warm: true } => stacks.prewarm(),
                bridge::Command::StackHelper { warm: false } => stacks.retire(),
                bridge::Command::StackSettings { id, change } => {
                    let result = stack_settings::update(&mut pins.borrow_mut(), id, change);
                    if result.is_ok() {
                        stacks.close();
                        send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                    }
                    report_pin_change(
                        "Couldn't change the folder stack",
                        result.err().as_deref(),
                    );
                }
                bridge::Command::OpenFolder { id } => {
                    if let Some(path) = pins.borrow().iter().find(|p| p.id == *id).and_then(Pin::folder_path) {
                        launcher::open_folder(path);
                    }
                }
                bridge::Command::ReloadDock => {
                    reload_dock_webview(&webview, &tooltip, &pins, &resolver);
                }
                bridge::Command::RestartSurfboard => {
                    restart_surfboard_service();
                }
                bridge::Command::QuitSurfboard => {
                    quit_surfboard_service();
                }
                bridge::Command::OpenSettings => {
                    open_settings(
                        &webview,
                        &config,
                        &settings_revision,
                        &settings_session,
                        &plate,
                        &tooltip,
                        &surface_preview_tx,
                        &surface_sync_tx,
                        &resolver,
                        &pins,
                        &last_ids,
                        &advanced_status,
                        &visibility_manager,
                        &dialog_host,
                        &preset_store,
                        &popup_style,
                    );
                }
                bridge::Command::DockMode { mode } => {
                    let mode = *mode;
                    config.borrow_mut().dock_mode = mode;
                    config::save(&config.borrow());
                    let _ =
                        surface_sync_tx.try_send(SurfaceSyncRequest::from_config(&config.borrow()));
                    surface_send(&plate, &format!("mode {mode}"));
                    send_dock_mode(&webview, mode);
                    visibility_manager.refresh_obstruction();
                    settings_changed(&settings_session, &settings_revision, &config.borrow());
                }
                bridge::Command::Launch { app_id } => {
                    dismiss_native_menu(&menu_helper);
                    launcher::launch_app(app_id);
                }
                bridge::Command::LaunchAction { app_id, action } => {
                    dismiss_native_menu(&menu_helper);
                    launcher::launch_action(app_id, action);
                }
                bridge::Command::Pin { app_id } => {
                    {
                        let mut p = pins.borrow_mut();
                        if !p.iter().any(|pin| pins::is_default_app_pin_for(pin, app_id)) {
                            p.push(pins::app_pin(app_id));
                            pins::save(&p);
                        }
                    }
                    send_pin_state(
                        &webview,
                        &mut resolver.borrow_mut(),
                        &pins.borrow(),
                        &last_tasks.borrow(),
                        &last_json,
                        false,
                    );
                }
                bridge::Command::Reorder { order } => {
                    {
                        let mut p = pins.borrow_mut();
                        // reorder by the given pin ids (drag order); pull each listed
                        // pin out in order, then append any the frontend didn't list.
                        let mut next: Vec<Pin> = Vec::with_capacity(p.len());
                        for id in order {
                            if let Some(pos) = p.iter().position(|pin| &pin.id == id) {
                                next.push(p.remove(pos));
                            }
                        }
                        next.append(&mut p);
                        *p = next;
                        pins::save(&p);
                    }
                    send_pin_state(
                        &webview,
                        &mut resolver.borrow_mut(),
                        &pins.borrow(),
                        &last_tasks.borrow(),
                        &last_json,
                        false,
                    );
                }
                bridge::Command::AddSeparator { at } => {
                    {
                        let mut p = pins.borrow_mut();
                        let pin = pins::separator_pin();
                        match at {
                            Some(i) => {
                                let i = (*i).min(p.len());
                                p.insert(i, pin);
                            }
                            None => p.push(pin),
                        }
                        pins::save(&p);
                    }
                    send_pin_state(
                        &webview,
                        &mut resolver.borrow_mut(),
                        &pins.borrow(),
                        &last_tasks.borrow(),
                        &last_json,
                        false,
                    );
                }
                bridge::Command::RemovePin { id } => {
                    {
                        let mut p = pins.borrow_mut();
                        p.retain(|pin| &pin.id != id);
                        pins::save(&p);
                    }
                    send_pin_state(
                        &webview,
                        &mut resolver.borrow_mut(),
                        &pins.borrow(),
                        &last_tasks.borrow(),
                        &last_json,
                        false,
                    );
                }
                bridge::Command::SetPresentation {
                    id,
                    name,
                    icon,
                    validate_icon,
                } => {
                    let icon_input = icon
                        .as_ref()
                        .map(|icon| (icon.src.as_str(), icon.value.as_str()));
                    let result = apply_presentation(
                        &pins,
                        &resolver,
                        id,
                        name.as_deref(),
                        icon_input,
                        *validate_icon,
                    );
                    if result.is_ok() {
                        send_pin_state(
                            &webview,
                            &mut resolver.borrow_mut(),
                            &pins.borrow(),
                            &last_tasks.borrow(),
                            &last_json,
                            false,
                        );
                    }
                    report_pin_change(
                        "Couldn't change the pin's name or icon",
                        result.err().as_deref(),
                    );
                }
                bridge::Command::ReloadPresentationIcon { id } => {
                    let spec = pins
                        .borrow()
                        .iter()
                        .find(|pin| &pin.id == id)
                        .and_then(|pin| pin.icon.clone());
                    let result = match spec {
                        Some(spec) => {
                            let mut resolver = resolver.borrow_mut();
                            resolver.invalidate_icon_override(spec.src.as_str(), &spec.value);
                            resolver
                                .resolve_icon_override(spec.src.as_str(), &spec.value)
                                .map(|_| ())
                        }
                        None => Err("This pin has no icon override".to_string()),
                    };
                    send_pin_state(
                        &webview,
                        &mut resolver.borrow_mut(),
                        &pins.borrow(),
                        &last_tasks.borrow(),
                        &last_json,
                        false,
                    );
                    report_pin_change(
                        "Couldn't reload the pin's icon",
                        result.err().as_deref(),
                    );
                }
                bridge::Command::SetMatch { id, match_spec } => {
                    let result = {
                        let app_id = pins
                            .borrow()
                            .iter()
                            .find(|pin| &pin.id == id)
                            .map(|pin| pin.source.app_id.clone())
                            .ok_or_else(|| "Pin no longer exists".to_string());
                        app_id.and_then(|app_id| {
                            let match_spec =
                                pins::normalize_match_spec(match_spec.as_ref(), app_id.as_deref())?;
                            let mut pins = pins.borrow_mut();
                            let pin = pins.iter_mut().find(|pin| &pin.id == id).unwrap();
                            pin.match_spec = match_spec;
                            pins::save(&pins);
                            Ok(())
                        })
                    };
                    if result.is_ok() {
                        send_pin_state(
                            &webview,
                            &mut resolver.borrow_mut(),
                            &pins.borrow(),
                            &last_tasks.borrow(),
                            &last_json,
                            false,
                        );
                    }
                    send_match_result(&webview, id, result.err().as_deref());
                }
                bridge::Command::EditPin {
                    id,
                    offset_x,
                    bottom,
                    focus,
                } => {
                    dialog_host.open_pin_edit(id, *offset_x, *bottom, focus);
                }
                bridge::Command::PinDrop { uris, at } => {
                    let uris = uris.clone();
                    let defaults = config.borrow().stacks.new_pins.clone();
                    let result = pin_external(
                        &webview,
                        &resolver,
                        &pins,
                        &last_tasks.borrow(),
                        &last_json,
                        &defaults,
                        &uris,
                        *at,
                    );
                    match result {
                        Ok(result) => send_drop_result(
                            &webview,
                            &result.added_pin_ids,
                            &result.already_app_ids,
                        ),
                        Err(error) => {
                            eprintln!("[pin-drop] {error}");
                            notify::action_error(pinning::REFUSED, &error.notice());
                            send_drop_result(&webview, &[], &[]);
                        }
                    }
                }
                bridge::Command::MinGeom { rects } => {
                    {
                        let mut g = min_geoms.borrow_mut();
                        g.clear();
                        for r in rects {
                            g.insert(r.uuid.clone(), (r.x, r.y, r.w, r.h));
                        }
                    }
                    if let Some(conn) = &conn {
                        apply_min_geoms(
                            &anchor.borrow(),
                            &proxies.borrow(),
                            &min_geoms.borrow(),
                            conn,
                        );
                    }
                }
                bridge::Command::Activate { .. }
                | bridge::Command::Minimize { .. }
                | bridge::Command::Close { .. }
                | bridge::Command::WindowState { .. }
                | bridge::Command::WindowMove { .. }
                | bridge::Command::WindowResize { .. }
                | bridge::Command::WindowDesktop { .. }
                | bridge::Command::WindowAllDesktops { .. }
                | bridge::Command::WindowNewDesktop { .. }
                | bridge::Command::WindowToggleDesktop { .. }
                | bridge::Command::WindowActivity { .. }
                | bridge::Command::WindowMoveActivity { .. }
                | bridge::Command::WindowAllActivities { .. } => {
                    dismiss_native_menu(&menu_helper);
                    if let Some(conn) = &conn {
                        bridge::control(&cmd, &proxies.borrow(), conn);
                    }
                }
            }
        });
        dock_surface.start(on_dock_message);
    }

    // A dock launch's process ended, however it ended: its bounce lands.
    {
        let webview = webview.clone();
        launch_watch::on_launch_end(move |id| {
            webview.call("launchEnded", &serde_json::Value::String(id.to_string()).to_string());
        });
    }

    // Places/Devices provider (slice 4): recompute + push on xbel/mount change
    // (JSON-compare dedupe collapses bursty mount signals); first push primes
    // the Ready resend cache.
    {
        let webview = webview.clone();
        let last_places_json = last_places_json.clone();
        let refresh = move || {
            let json = serde_json::to_string(&places::snapshot()).unwrap_or_else(|_| "[]".into());
            if *last_places_json.borrow() == json {
                return;
            }
            *last_places_json.borrow_mut() = json.clone();
            push_places(&webview, &json);
        };
        refresh();
        // process-lifetime monitors; dropping them would silence the watch
        std::mem::forget(places::watch(refresh));
    }

    // Rust -> dock: the running activities, pushed when they change.
    {
        let (atx, arx) = async_channel::unbounded::<Vec<activities::Activity>>();
        activities::spawn(atx);
        let webview = webview.clone();
        let last_activities_json = last_activities_json.clone();
        rt::spawn(async move {
            while let Ok(list) = arx.recv().await {
                let json = serde_json::to_string(&list).unwrap_or_else(|_| "[]".into());
                if *last_activities_json.borrow() != json {
                    *last_activities_json.borrow_mut() = json.clone();
                    push_activities(&webview, &json);
                }
            }
        });
    }

    // Rust -> dock: stream MPRIS player snapshots from the D-Bus thread. The
    // watcher sends on every change; serialize once here and push only when
    // the JSON actually differs (players re-announce identical state a lot).
    if let Some(mpris_conn) = mpris_conn.clone() {
        let (ptx, prx) = async_channel::unbounded::<Vec<mpris::Player>>();
        mpris::spawn(mpris_conn, ptx);
        let webview = webview.clone();
        let last_players_json = last_players_json.clone();
        rt::spawn(async move {
            while let Ok(mut players) = prx.recv().await {
                while let Ok(newer) = prx.try_recv() {
                    players = newer; // collapse bursts like the task stream
                }
                let json = serde_json::to_string(&players).unwrap_or_else(|_| "[]".into());
                if *last_players_json.borrow() == json {
                    continue;
                }
                *last_players_json.borrow_mut() = json.clone();
                push_players(&webview, &json);
            }
        });
    }

    // Rust -> dock: stream window snapshots from the wl thread
    if let Some(conn) = conn {
        let (tx, rx) = async_channel::unbounded::<wl::Snapshot>();
        let (anchor_tx, anchor_rx) = async_channel::bounded::<WlSurface>(1);
        let conn_apply = conn.clone();
        wl::spawn(conn, tx, anchor_tx);

        // The wl thread publishes the mapped anchor surface, and again each
        // time it is made anew (its output went away); store it and apply the
        // geometry already known to the windows present.
        {
            let anchor = anchor.clone();
            let proxies = proxies.clone();
            let min_geoms = min_geoms.clone();
            let conn = conn_apply.clone();
            rt::spawn(async move {
                while let Ok(surface) = anchor_rx.recv().await {
                    *anchor.borrow_mut() = Some(surface);
                    apply_min_geoms(
                        &anchor.borrow(),
                        &proxies.borrow(),
                        &min_geoms.borrow(),
                        &conn,
                    );
                }
            });
        }

        let webview = webview.clone();
        let pins = pins.clone();
        let resolver = resolver.clone();
        let last_ids = last_ids.clone();
        let last_tasks = last_tasks.clone();
        let last_json = last_json.clone();
        let last_desktops_json = last_desktops_json.clone();
        let visibility_manager = visibility_manager.clone();
        let conn = conn_apply;
        rt::spawn(async move {
            while let Ok(mut snapshot) = rx.recv().await {
                // A heavy app map fires a burst of window events; only the newest
                // state matters. Collapse anything already queued so we do ONE
                // serialize + send instead of N interrupts into the dock
                // surface while an animation is playing.
                while let Ok(newer) = rx.try_recv() {
                    snapshot = newer;
                }
                let mut map = proxies.borrow_mut();
                map.clear();
                let mut ids: Vec<String> = Vec::with_capacity(snapshot.windows.len());
                // The hot per-window payload is the light `Task` itself (no name /
                // icon) — those are shipped once per app_id via setAppMeta below, so
                // a launch burst never re-marshals base64 icons through the bridge.
                let tasks: Vec<wl::Task> = snapshot
                    .windows
                    .iter()
                    .map(|(t, p)| {
                        map.insert(t.uuid.clone(), p.clone());
                        ids.push(t.app_id.clone());
                        t.clone()
                    })
                    .collect();
                drop(map);

                // Virtual-desktop list for the menu's Desktops submenu —
                // pushed only when it actually changes (rename/add/remove/switch).
                let desktops_json =
                    serde_json::to_string(&snapshot.desktops).unwrap_or_else(|_| "[]".into());
                if *last_desktops_json.borrow() != desktops_json {
                    *last_desktops_json.borrow_mut() = desktops_json.clone();
                    push_desktops(&webview, &desktops_json);
                }

                // Repoint each live window at its matched dock tile. Geometry may
                // still be from the previous frontend frame; the next MinGeom push
                // refreshes it after reconciliation.
                apply_min_geoms(
                    &anchor.borrow(),
                    &proxies.borrow(),
                    &min_geoms.borrow(),
                    &conn,
                );

                send_app_meta(
                    &webview,
                    &mut resolver.borrow_mut(),
                    &mut sent_meta.borrow_mut(),
                    &ids,
                );
                *last_ids.borrow_mut() = ids;
                *last_tasks.borrow_mut() = tasks;
                visibility_manager.update_showing_desktop(snapshot.showing_desktop);
                visibility_manager.update_desktops(&snapshot.desktops);
                push_matched_tasks(
                    &webview,
                    &last_tasks.borrow(),
                    &pins.borrow(),
                    &last_json,
                    false,
                );
            }
        });
    }

    // Development/profiling hook: open Settings without synthesizing a native
    // context-menu click.
    if std::env::var_os("SURFBOARD_OPEN_SETTINGS").is_some() {
        open_settings(
            &webview,
            &config,
            &settings_revision,
            &settings_session,
            &plate,
            &tooltip,
            &surface_preview_tx,
            &surface_sync_tx,
            &resolver,
            &pins,
            &last_ids,
            &advanced_status,
            &visibility_manager,
            &dialog_host,
            &preset_store,
            &popup_style,
        );
    }

    // ZPR-25: the plate shares the Top layer with the dock surface. KWin stacks
    // same-layer surfaces by map order, and the plate maps last (it waits for the
    // surface's first size). The surface maps its own window on setIconsStacked,
    // so sending it once the plate has mapped puts the icons above the plate.
    // The plate announces its later re-maps too (an output gone): the icons
    // then map again above it (src/icon_stacking.rs).
    if let Some(stdout) = plate_stdout {
        let (mtx, mrx) = async_channel::unbounded::<icon_stacking::PlateLine>();
        std::thread::spawn(move || {
            use std::io::BufRead;
            // Drain stdout to its end so the pipe can't fill.
            for line in std::io::BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if let Some(event) = icon_stacking::parse_plate_line(&line) {
                    let _ = mtx.send_blocking(event);
                }
            }
        });
        let icon_stacking = icon_stacking.clone();
        let webview = webview.clone();
        rt::spawn(async move {
            while let Ok(event) = mrx.recv().await {
                let action = {
                    let mut stacking = icon_stacking.borrow_mut();
                    match event {
                        icon_stacking::PlateLine::Mapped => stacking.plate_mapped(),
                        icon_stacking::PlateLine::Unmapped => stacking.plate_unmapped(),
                    }
                };
                apply_icon_stacking(&webview, &icon_stacking, action);
            }
            // The plate exited: nothing to wait for.
            let action = icon_stacking.borrow_mut().plate_gone();
            apply_icon_stacking(&webview, &icon_stacking, action);
        });
    } else {
        // No plate: the surface maps on Ready.
        icon_stacking.borrow_mut().plate_gone();
    }
}

/// SURFBOARD_VIS_DEBUG=1 host-side slide-protocol tracing (the plate logs its
/// own side of the stream under the same variable, so the two interleave).
fn host_vis_debug(message: &str) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("SURFBOARD_VIS_DEBUG").is_some()) {
        eprintln!("[vis host] {message}");
    }
}

/// The SURFBOARD_VIS_DEBUG lines' clock: wall-clock milliseconds, mod 100 s.
fn vis_clock_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() % 100_000)
        .unwrap_or(0)
}

/// Hover-path tracing for the stuck-magnification hunt (ZPR-29). With
/// SURFBOARD_HOVER_DEBUG=1 the host logs the pointer events it sees (the edge
/// strip's crossings, the surface's `surfacepointer` reports) and its silhouette
/// decisions.
fn hover_debug_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SURFBOARD_HOVER_DEBUG").is_some())
}

/// Reveal-path tracing: with SURFBOARD_REVEAL_DEBUG=1 the dock surface logs its
/// `[slide]` lines (to its Quickshell instance log).
fn reveal_debug_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SURFBOARD_REVEAL_DEBUG").is_some())
}

fn hover_debug(message: &str) {
    if !hover_debug_enabled() {
        return;
    }
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() % 100_000)
        .unwrap_or(0);
    eprintln!("[hover gtk {ms}] {message}");
}

/// Push a task-list JSON array into the frontend.
fn push_tasks(webview: &DockView, json: &str) {
    webview.call("setTasks", &json);
}

/// Push the virtual-desktop list used by the context menu's Move-to-Desktop section.
fn push_desktops(webview: &DockView, json: &str) {
    webview.call("setDesktops", &json);
}

/// Push the running activities used by the context menu's Show in Activities.
fn push_activities(webview: &DockView, json: &str) {
    webview.call("setActivities", &json);
}

/// Push the MPRIS player list used by the context menu's media section.
fn push_players(webview: &DockView, json: &str) {
    webview.call("setPlayers", &json);
}

/// Push the Places/Devices list used by file-manager menus (slice 4).
fn push_places(webview: &DockView, json: &str) {
    webview.call("setPlaces", &json);
}

/// Return one lazy Recent Files result. JSON encoding every argument keeps the
/// callback safe for arbitrary app ids, session request ids, and file names.
fn push_recent_files_result(webview: &DockView, response: &recents::Response) {
    let request_id = serde_json::to_string(&response.request_id).unwrap_or_else(|_| "\"\"".into());
    let app_id = serde_json::to_string(&response.app_id).unwrap_or_else(|_| "\"\"".into());
    let items = serde_json::to_string(&response.items).unwrap_or_else(|_| "[]".into());
    webview.call("recentFilesResult", &format!("{request_id}, {app_id}, {items}"));
}

fn push_recent_files_config(webview: &DockView, config: &config::RecentFilesConfig) {
    let json = serde_json::to_string(config).unwrap_or_else(|_| "{}".into());
    webview.call("setRecentFilesConfig", &json);
}

fn push_menu_settings(webview: &DockView, settings: &config::MenuSettings) {
    let json = serde_json::to_string(settings).unwrap_or_else(|_| "{}".into());
    webview.call("setMenuSettings", &json);
}

/// Settings → Stacks → New folders: what a folder pin's "Default" item count
/// means in its menu.
fn push_stack_defaults(webview: &DockView, defaults: &config::stacks::PinDefaults) {
    let json =
        serde_json::json!({"fan_limit": defaults.fan_limit, "grid_limit": defaults.grid_limit});
    webview.call("setStackDefaults", &json.to_string());
}

fn push_thumbs_config(webview: &DockView, config: &config::Config) {
    let payload = serde_json::json!({
        "single_window": config.thumb_single_window,
        "thumbnail_width": config.window_previews.thumbnail_width,
        "thumbnail_height": config.window_previews.thumbnail_height,
        "tile_gap": config.window_previews.tile_gap,
        "panel_padding": config.window_previews.panel_padding,
    });
    let json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into());
    webview.call("setThumbsConfig", &json);
}

fn push_surface_settings(webview: &DockView, settings: &config::SurfaceSettings) {
    let json = serde_json::to_string(settings).unwrap_or_else(|_| "{}".into());
    webview.call("setSurfaceSettings", &json);
}

fn push_layout_settings(webview: &DockView, settings: &config::LayoutSettings) {
    let json = serde_json::to_string(settings).unwrap_or_else(|_| "{}".into());
    webview.call("setLayoutSettings", &json);
}

/// The family CSS `system-ui` resolves to on the GTK side (the font Pango loads
/// for the fontconfig alias, src/tooltip_measure.rs). The QML surface measures
/// and draws its text (tooltip widths, the badge) in it.
fn push_system_font(webview: &DockView) {
    let family = tooltip_measure::system_family();
    webview.call("setSystemFont", &serde_json::json!({ "family": family }).to_string());
}

/// The plate has mapped: the surface may map above it and reveal its icons.
fn push_icons_stacked(webview: &DockView) {
    webview.call("setIconsStacked", "");
}

/// Carry out an [`icon_stacking`] decision on the dock surface.
fn apply_icon_stacking(
    webview: &DockView,
    stacking: &Rc<RefCell<icon_stacking::IconStacking>>,
    action: icon_stacking::Action,
) {
    match action {
        icon_stacking::Action::None => {}
        icon_stacking::Action::Stack => push_icons_stacked(webview),
        icon_stacking::Action::Restack => {
            eprintln!("[dock] the icons map again above the plate");
            webview.call("restackIcons", "");
        }
        icon_stacking::Action::RestackAfter(wait) => {
            let webview = webview.clone();
            let stacking = stacking.clone();
            rt::timeout_once(wait, move || {
                let action = stacking.borrow_mut().restack_due();
                apply_icon_stacking(&webview, &stacking, action);
            });
        }
    }
}

fn push_behavior_settings(webview: &DockView, settings: &config::BehaviorSettings) {
    let json = serde_json::to_string(settings).unwrap_or_else(|_| "{}".into());
    webview.call("setBehaviorSettings", &json);
}

fn open_settings(
    dock_webview: &DockView,
    config: &Rc<RefCell<config::Config>>,
    revision: &Rc<Cell<u64>>,
    slot: &SettingsSlot,
    plate: &SurfaceChild,
    tooltip: &SurfaceChild,
    surface_preview_tx: &async_channel::Sender<config::SurfaceSettings>,
    surface_sync_tx: &async_channel::Sender<SurfaceSyncRequest>,
    resolver: &Rc<RefCell<apps::Resolver>>,
    pins: &Rc<RefCell<Vec<Pin>>>,
    last_ids: &Rc<RefCell<Vec<String>>>,
    advanced_status: &Rc<RefCell<AdvancedRuntimeStatus>>,
    visibility_manager: &DockVisibilityManager,
    dialog_host: &DialogHost,
    preset_store: &Rc<RefCell<presets::Store>>,
    popup_style: &Rc<PopupStyle>,
) {
    if let Some(session) = slot.borrow().as_ref() {
        session.webview.present();
        return;
    }
    // Fresh listing for a fresh window: the folder is the list, and anything
    // may have happened to it since the last time this window was up.
    preset_store.borrow_mut().rescan();

    let requested_size = config.borrow().settings_window.clone();

    let surface_preview_dirty = Rc::new(Cell::new(false));
    let layout_preview_dirty = Rc::new(Cell::new(false));
    let behavior_preview_dirty = Rc::new(Cell::new(false));
    let window_preview_dirty = Rc::new(Cell::new(false));
    // The popup radius in the kwinrc row, written at startup with the rest.
    let popup_radius_synced = Rc::new(Cell::new(config.borrow().window_previews.corner_radius));
    let files_menu_dirty = Rc::new(Cell::new(false));
    let stacks_dirty = Rc::new(Cell::new(false));
    let settings_applications = settings_application_catalog(
        &mut resolver.borrow_mut(),
        &pins.borrow(),
        &last_ids.borrow(),
        &config.borrow().recent_files,
    );

    // Page messages; the Settings process acts on its window commands itself.
    let on_message = {
        let config = config.clone();
        let revision = revision.clone();
        let dock_webview = dock_webview.clone();
        let plate = plate.clone();
        let tooltip = tooltip.clone();
        let slot = slot.clone();
        let surface_preview_tx = surface_preview_tx.clone();
        let surface_sync_tx = surface_sync_tx.clone();
        let surface_preview_dirty = surface_preview_dirty.clone();
        let layout_preview_dirty = layout_preview_dirty.clone();
        let behavior_preview_dirty = behavior_preview_dirty.clone();
        let window_preview_dirty = window_preview_dirty.clone();
        let popup_radius_synced = popup_radius_synced.clone();
        let popup_style = popup_style.clone();
        let files_menu_dirty = files_menu_dirty.clone();
        let stacks_dirty = stacks_dirty.clone();
        let settings_applications = settings_applications.clone();
        let advanced_status = advanced_status.clone();
        let visibility_manager = visibility_manager.clone();
        let dialog_host = dialog_host.clone();
        let preset_store = preset_store.clone();
        let pins = pins.clone();
        let resolver = resolver.clone();
        move |webview: &SettingsView, raw: String| {
            let Some(command) = bridge::parse_settings(&raw) else {
                return;
            };
            match command {
                bridge::SettingsCommand::Ready => {
                    // Rebuild the cache from the scan this window did on open,
                    // then push — one snapshot, carrying the current folder.
                    preset_state_changed(&slot, &revision, &config.borrow(), &preset_store);
                    push_settings_catalog(&webview, &settings_applications);
                    spawn_updates_probe(&webview);
                }
                bridge::SettingsCommand::SurfacePreview { patch } => {
                    let mut next = config.borrow().surfaces.clone();
                    next.apply_patch(&patch);
                    apply_surface_settings(
                        next,
                        &config,
                        &dock_webview,
                        &plate,
                        &tooltip,
                        &surface_preview_tx,
                        &slot,
                        &revision,
                        &popup_style,
                    );
                    surface_preview_dirty.set(true);
                }
                bridge::SettingsCommand::SurfaceCommit { patch } => {
                    let mut next = config.borrow().surfaces.clone();
                    next.apply_patch(&patch);
                    let next = apply_surface_settings(
                        next,
                        &config,
                        &dock_webview,
                        &plate,
                        &tooltip,
                        &surface_preview_tx,
                        &slot,
                        &revision,
                        &popup_style,
                    );
                    persist_surface_settings(&config, &surface_sync_tx, &next);
                    surface_preview_dirty.set(false);
                }
                bridge::SettingsCommand::ResetSurface { target } => {
                    let mut next = config.borrow().surfaces.clone();
                    let baseline = baseline_of(&config, &preset_store).surfaces;
                    match target {
                        bridge::SurfaceTarget::Plate => next.plate = baseline.plate,
                        bridge::SurfaceTarget::Tooltip => next.tooltip = baseline.tooltip,
                        bridge::SurfaceTarget::CounterBadge => {
                            next.counter_badge = baseline.counter_badge
                        }
                        bridge::SurfaceTarget::All => next = baseline,
                    }
                    let next = apply_surface_settings(
                        next,
                        &config,
                        &dock_webview,
                        &plate,
                        &tooltip,
                        &surface_preview_tx,
                        &slot,
                        &revision,
                        &popup_style,
                    );
                    persist_surface_settings(&config, &surface_sync_tx, &next);
                    surface_preview_dirty.set(false);
                }
                bridge::SettingsCommand::LayoutPreview { patch } => {
                    let mut next = config.borrow().layout.clone();
                    next.apply_patch(&patch);
                    apply_layout_settings(
                        next,
                        &config,
                        &dock_webview,
                        &slot,
                        &revision,
                        &visibility_manager,
                    );
                    layout_preview_dirty.set(true);
                }
                bridge::SettingsCommand::LayoutCommit { patch } => {
                    let mut next = config.borrow().layout.clone();
                    next.apply_patch(&patch);
                    apply_layout_settings(
                        next,
                        &config,
                        &dock_webview,
                        &slot,
                        &revision,
                        &visibility_manager,
                    );
                    persist_layout_settings(&config);
                    layout_preview_dirty.set(false);
                }
                bridge::SettingsCommand::ResetLayout => {
                    let baseline = baseline_of(&config, &preset_store).layout;
                    apply_layout_settings(
                        baseline,
                        &config,
                        &dock_webview,
                        &slot,
                        &revision,
                        &visibility_manager,
                    );
                    persist_layout_settings(&config);
                    layout_preview_dirty.set(false);
                }
                bridge::SettingsCommand::DockMode { mode } => {
                    config.borrow_mut().dock_mode = mode;
                    let _ =
                        surface_sync_tx.try_send(SurfaceSyncRequest::from_config(&config.borrow()));
                    send_dock_mode(&dock_webview, mode);
                    surface_send(&plate, &format!("mode {mode}"));
                    visibility_manager.refresh_obstruction();
                    config::save(&config.borrow());
                    settings_changed(&slot, &revision, &config.borrow());
                }
                bridge::SettingsCommand::BehaviorPreview { patch } => {
                    let mut next = config.borrow().behavior.clone();
                    next.apply_patch(&patch);
                    apply_behavior_settings(
                        next,
                        &config,
                        &dock_webview,
                        &slot,
                        &revision,
                        &visibility_manager,
                    );
                    behavior_preview_dirty.set(true);
                }
                bridge::SettingsCommand::BehaviorCommit { patch } => {
                    let mut next = config.borrow().behavior.clone();
                    next.apply_patch(&patch);
                    apply_behavior_settings(
                        next,
                        &config,
                        &dock_webview,
                        &slot,
                        &revision,
                        &visibility_manager,
                    );
                    persist_behavior_settings(&config);
                    behavior_preview_dirty.set(false);
                }
                bridge::SettingsCommand::ResetBehavior => {
                    let baseline = baseline_of(&config, &preset_store);
                    let mode = baseline.dock_mode;
                    config.borrow_mut().dock_mode = mode;
                    let _ =
                        surface_sync_tx.try_send(SurfaceSyncRequest::from_config(&config.borrow()));
                    apply_behavior_settings(
                        baseline.behavior,
                        &config,
                        &dock_webview,
                        &slot,
                        &revision,
                        &visibility_manager,
                    );
                    send_dock_mode(&dock_webview, mode);
                    surface_send(&plate, &format!("mode {mode}"));
                    persist_behavior_settings(&config);
                    behavior_preview_dirty.set(false);
                }
                bridge::SettingsCommand::PreviewSettingsPreview { patch } => {
                    let mut next = config.borrow().window_previews.clone();
                    next.apply_patch(&patch, &config.borrow().surfaces.plate);
                    apply_window_preview_settings(
                        next,
                        &config,
                        &dock_webview,
                        &slot,
                        &revision,
                        &popup_style,
                    );
                    window_preview_dirty.set(true);
                }
                bridge::SettingsCommand::PreviewSettingsCommit { patch } => {
                    let mut next = config.borrow().window_previews.clone();
                    next.apply_patch(&patch, &config.borrow().surfaces.plate);
                    apply_window_preview_settings(
                        next,
                        &config,
                        &dock_webview,
                        &slot,
                        &revision,
                        &popup_style,
                    );
                    persist_window_preview_settings(&config, &surface_sync_tx, &popup_radius_synced);
                    window_preview_dirty.set(false);
                }
                bridge::SettingsCommand::SetPreviewSingle { enabled } => {
                    config.borrow_mut().thumb_single_window = enabled;
                    push_thumbs_config(&dock_webview, &config.borrow());
                    config::save(&config.borrow());
                    settings_changed(&slot, &revision, &config.borrow());
                }
                bridge::SettingsCommand::ResetPreviewSettings { target } => {
                    let baseline = baseline_of(&config, &preset_store);
                    let next = match target {
                        Some(target) => {
                            let mut next = config.borrow().window_previews.clone();
                            next.reset(target, &baseline.window_previews);
                            next
                        }
                        None => {
                            config.borrow_mut().thumb_single_window = baseline.thumb_single_window;
                            baseline.window_previews
                        }
                    };
                    apply_window_preview_settings(
                        next,
                        &config,
                        &dock_webview,
                        &slot,
                        &revision,
                        &popup_style,
                    );
                    persist_window_preview_settings(&config, &surface_sync_tx, &popup_radius_synced);
                    window_preview_dirty.set(false);
                }
                bridge::SettingsCommand::FilesMenuPreview { patch } => {
                    apply_files_menu_settings(&patch, &config, &dock_webview, &slot, &revision);
                    files_menu_dirty.set(true);
                }
                bridge::SettingsCommand::FilesMenuCommit { patch } => {
                    apply_files_menu_settings(&patch, &config, &dock_webview, &slot, &revision);
                    persist_files_menu_settings(&config);
                    files_menu_dirty.set(false);
                }
                bridge::SettingsCommand::RecentOverride { app_id, enabled } => {
                    let Some(app_id) = normalized_override_app_id(&app_id) else {
                        return;
                    };
                    if let Some(enabled) = enabled {
                        config
                            .borrow_mut()
                            .recent_files
                            .app_overrides
                            .insert(app_id, enabled);
                    } else {
                        config
                            .borrow_mut()
                            .recent_files
                            .app_overrides
                            .remove(&app_id);
                    }
                    push_recent_files_config(&dock_webview, &config.borrow().recent_files);
                    persist_files_menu_settings(&config);
                    settings_changed(&slot, &revision, &config.borrow());
                }
                bridge::SettingsCommand::ResetFilesMenu => {
                    let baseline = baseline_of(&config, &preset_store);
                    config.borrow_mut().recent_files = baseline.recent_files;
                    config.borrow_mut().menus = baseline.menus;
                    push_recent_files_config(&dock_webview, &config.borrow().recent_files);
                    push_menu_settings(&dock_webview, &config.borrow().menus);
                    persist_files_menu_settings(&config);
                    settings_changed(&slot, &revision, &config.borrow());
                    files_menu_dirty.set(false);
                }
                // Stack settings reach the helper with its next opening; a
                // stack cannot be open while Settings has keyboard focus.
                bridge::SettingsCommand::StacksPreview { patch } => {
                    apply_stack_settings(&patch, &config, &dock_webview, &slot, &revision);
                    stacks_dirty.set(true);
                }
                bridge::SettingsCommand::StacksCommit { patch } => {
                    apply_stack_settings(&patch, &config, &dock_webview, &slot, &revision);
                    config::save(&config.borrow());
                    stacks_dirty.set(false);
                }
                bridge::SettingsCommand::ResetStacks { target } => {
                    let baseline = baseline_of(&config, &preset_store).stacks;
                    config.borrow_mut().stacks.reset(target, &baseline);
                    push_stack_defaults(&dock_webview, &config.borrow().stacks.new_pins);
                    config::save(&config.borrow());
                    settings_changed(&slot, &revision, &config.borrow());
                    stacks_dirty.set(false);
                }
                bridge::SettingsCommand::SavePreset { name } => {
                    let settings = config.borrow().dock_settings();
                    match save_preset(&preset_store, &name, &settings) {
                        Ok(saved) => {
                            // Saving claims the baseline, as it always has: the
                            // dots now measure against what was just captured.
                            config.borrow_mut().active_preset = Some(saved);
                            config::save(&config.borrow());
                            let _ = surface_sync_tx
                                .try_send(SurfaceSyncRequest::from_config(&config.borrow()));
                            preset_state_changed(
                                &slot,
                                &revision,
                                &config.borrow(),
                                &preset_store,
                            );
                            surface_preview_dirty.set(false);
                            layout_preview_dirty.set(false);
                            behavior_preview_dirty.set(false);
                            window_preview_dirty.set(false);
                            files_menu_dirty.set(false);
                        }
                        // Writing a preset can fail now that it is a file of
                        // its own; saying so beats a button that does nothing.
                        Err(error) => {
                            push_preset_notice(&slot, "error", &error.to_string())
                        }
                    }
                }
                bridge::SettingsCommand::LoadPreset { name } => {
                    let preset = preset_store.borrow_mut().settings(&name);
                    if let Some(settings) = preset {
                        apply_complete_dock_settings(
                            settings,
                            Some(name),
                            &config,
                            &dock_webview,
                            &plate,
                            &tooltip,
                            &surface_preview_tx,
                            &surface_sync_tx,
                            &slot,
                            &revision,
                            &visibility_manager,
                            &popup_style,
                        );
                        surface_preview_dirty.set(false);
                        layout_preview_dirty.set(false);
                        behavior_preview_dirty.set(false);
                        window_preview_dirty.set(false);
                        files_menu_dirty.set(false);
                    }
                }
                bridge::SettingsCommand::DeletePreset { name } => {
                    // Confirm first; the delete itself happens when the dialog
                    // comes back accepted (DialogKind::DeletePreset).
                    // Exact match, not the case-insensitive one: `remove`
                    // takes an exact name, so anything looser would confirm a
                    // delete that then finds nothing.
                    if preset_store.borrow_mut().contains(&name) {
                        dialog_host.open_preset_delete(&name);
                    }
                }
                bridge::SettingsCommand::ExportPreset { name, include_pins } => {
                    let baseline = baseline_of(&config, &preset_store);
                    let payload = {
                        let config = config.borrow();
                        match &name {
                            // A saved preset exports what it holds, not what the
                            // dock currently looks like.
                            Some(name) => preset_store
                                .borrow_mut()
                                .settings(name)
                                .map(|settings| (name.clone(), settings)),
                            // No name: the live settings. They borrow the
                            // baseline's name only while they still ARE it —
                            // once the user has changed something, a file called
                            // "Night" would be a different dock than the Night
                            // preset sitting next to it.
                            None => {
                                let live = config.dock_settings();
                                let label = match &config.active_preset {
                                    Some(name) if baseline == live => {
                                        name.clone()
                                    }
                                    _ => "Current settings".into(),
                                };
                                Some((label, live))
                            }
                        }
                    };
                    let Some((label, settings)) = payload else {
                        return;
                    };
                    let portable_pins = include_pins.then(|| pins::portable_pins(&pins.borrow()));
                    let exported_pin_count = portable_pins.as_ref().map(Vec::len);
                    let text = preset_file::encode_export(
                        &label,
                        &settings,
                        portable_pins.as_deref(),
                    );
                    let chooser = portal::choose_file(portal::Request::Save {
                        title: format!("Export \u{201c}{label}\u{201d}"),
                        suggested: preset_file::suggested_file_name(&label),
                    });
                    let slot = slot.clone();
                    rt::spawn(async move {
                        match chooser.recv().await {
                            Ok(portal::Outcome::Picked(path)) => match std::fs::write(&path, text) {
                                Ok(()) => {
                                    let detail = exported_pin_count
                                        .map(|count| format!(" with {}", pin_count(count)))
                                        .unwrap_or_default();
                                    push_preset_notice(
                                        &slot,
                                        "ok",
                                        &format!(
                                            "Exported{detail} to {}",
                                            display_path(&path)
                                        ),
                                    )
                                }
                                Err(error) => push_preset_notice(
                                    &slot,
                                    "error",
                                    &format!("Could not write that file: {error}"),
                                ),
                            },
                            Ok(portal::Outcome::Failed(message)) => {
                                push_preset_notice(&slot, "error", &message)
                            }
                            // Cancelled, or the host is shutting down: no news.
                            _ => {}
                        }
                    });
                }
                bridge::SettingsCommand::RescanPresets => {
                    preset_store.borrow_mut().rescan();
                    preset_state_changed(&slot, &revision, &config.borrow(), &preset_store);
                }
                bridge::SettingsCommand::ImportPreset => {
                    let chooser = portal::choose_file(portal::Request::Open {
                        title: "Import preset".into(),
                    });
                    let slot = slot.clone();
                    let dialog_host = dialog_host.clone();
                    let preset_store = preset_store.clone();
                    rt::spawn(async move {
                        let path = match chooser.recv().await {
                            Ok(portal::Outcome::Picked(path)) => path,
                            Ok(portal::Outcome::Failed(message)) => {
                                push_preset_notice(&slot, "error", &message);
                                return;
                            }
                            _ => return,
                        };
                        // A preset is a few KB of JSON. Size-check before
                        // reading so picking a disk image loads a message
                        // rather than the disk image.
                        let oversized = std::fs::metadata(&path)
                            .map(|meta| meta.len() > MAX_PRESET_FILE_BYTES)
                            .unwrap_or(false);
                        if oversized {
                            push_preset_notice(
                                &slot,
                                "error",
                                "That file is far too large to be a preset.",
                            );
                            return;
                        }
                        let Ok(raw) = std::fs::read_to_string(&path) else {
                            push_preset_notice(&slot, "error", "That file could not be read.");
                            return;
                        };
                        // Envelope failures never reach the dialog: there is
                        // nothing to name yet, so they are reported where the
                        // Import button is.
                        let imported = match preset_file::decode(&raw) {
                            Ok(imported) => imported,
                            Err(message) => {
                                push_preset_notice(&slot, "error", &message);
                                return;
                            }
                        };
                        let source = if imported.name.trim().is_empty() {
                            preset_name_from_path(&path)
                        } else {
                            imported.name.clone()
                        };
                        let imported_pins = imported.pins.as_deref().map(|portable| {
                            pins::prepare_portable_pins(portable, apps::desktop_entry_exists)
                        });
                        let prefilled = preset_store.borrow_mut().unique_name(&source);
                        dialog_host.open_preset_import(
                            &source,
                            &prefilled,
                            imported.settings,
                            imported_pins,
                        );
                    });
                }
                bridge::SettingsCommand::LoadDefaults => {
                    apply_complete_dock_settings(
                        config::DockSettings::default(),
                        None,
                        &config,
                        &dock_webview,
                        &plate,
                        &tooltip,
                        &surface_preview_tx,
                        &surface_sync_tx,
                        &slot,
                        &revision,
                        &visibility_manager,
                        &popup_style,
                    );
                    surface_preview_dirty.set(false);
                    layout_preview_dirty.set(false);
                    behavior_preview_dirty.set(false);
                    window_preview_dirty.set(false);
                    files_menu_dirty.set(false);
                }
                bridge::SettingsCommand::ResyncBetterBlur => {
                    advanced_status.borrow_mut().begin_resync();
                    push_advanced_status(&webview, &advanced_status.borrow());
                    let surfaces = config.borrow().surfaces.clone();
                    let _ = surface_preview_tx.try_send(surfaces.clone());
                    let _ =
                        surface_sync_tx.try_send(SurfaceSyncRequest::from_config(&config.borrow()));
                }
                bridge::SettingsCommand::ReloadDock => {
                    reload_dock_webview(&dock_webview, &tooltip, &pins, &resolver);
                }
                bridge::SettingsCommand::RestartSurfboard => {
                    restart_surfboard_service();
                }
                bridge::SettingsCommand::CheckUpdates => {
                    spawn_updates_probe(&webview);
                }
                bridge::SettingsCommand::OpenUrl { url } => {
                    if url.starts_with("https://") || url.starts_with("http://") {
                        if let Err(error) = desktop_app::launch_default_for_uri(&url) {
                            eprintln!("[settings] open {url:?}: {error}");
                        }
                    } else {
                        eprintln!("[settings] refusing to open non-http url {url:?}");
                    }
                }
            }
        }
    };

    // The window closed (or its process ended): keep what it changed.
    let on_closed = {
        let slot = slot.clone();
        let config = config.clone();
        let surface_sync_tx = surface_sync_tx.clone();
        let advanced_status = advanced_status.clone();
        let visibility_manager = visibility_manager.clone();
        move || {
            visibility_manager.clear_edge_hint();
            // A pointer can leave the window before its final pointer-up. The
            // in-memory canonical preview is still authoritative; flush it so
            // closing Settings never silently rolls a visible change back.
            if surface_preview_dirty.replace(false) {
                let next = config.borrow().surfaces.clone();
                persist_surface_settings(&config, &surface_sync_tx, &next);
            }
            if layout_preview_dirty.replace(false) {
                persist_layout_settings(&config);
            }
            if behavior_preview_dirty.replace(false) {
                persist_behavior_settings(&config);
            }
            if window_preview_dirty.replace(false) {
                persist_window_preview_settings(&config, &surface_sync_tx, &popup_radius_synced);
            }
            if files_menu_dirty.replace(false) {
                persist_files_menu_settings(&config);
            }
            if stacks_dirty.replace(false) {
                config::save(&config.borrow());
            }
            config::save(&config.borrow());
            advanced_status.borrow_mut().settings_surface_mask = false;
            if slot.borrow_mut().take().is_some() {
                eprintln!("[settings] Settings closed; its process exits");
            }
            // Serving Settings (snapshots, the catalog, preset scans) leaves
            // freed heap that glibc keeps: the host stayed 9 MiB up after a
            // Settings session until it is handed back (docs/qml-dock-port.md,
            // slice 6 log).
            unsafe extern "C" {
                fn malloc_trim(pad: usize) -> i32;
            }
            unsafe { malloc_trim(0) };
        }
    };

    let view = {
        let config = config.clone();
        let advanced_status = advanced_status.clone();
        SettingsView::open(requested_size.width, requested_size.height, move |view, event| {
            match event {
                settings_view::Event::Message(raw) => on_message(view, raw),
                settings_view::Event::Opened { width, height, mask } => {
                    // The size it opened at, fitted to the monitor.
                    config.borrow_mut().settings_window.set(width, height);
                    advanced_status.borrow_mut().settings_surface_mask = mask;
                }
                settings_view::Event::Resized { width, height } => {
                    let changed = {
                        let mut config = config.borrow_mut();
                        let previous = config.settings_window.clone();
                        config.settings_window.set(width, height);
                        config.settings_window != previous
                    };
                    if changed {
                        config::save(&config.borrow());
                    }
                }
                settings_view::Event::Closed => on_closed(),
            }
        })
    };
    let Some(view) = view else {
        return;
    };
    *slot.borrow_mut() = Some(SettingsSession {
        webview: view,
        runtime: advanced_status.clone(),
        presets: RefCell::new(PresetView::build(
            &config.borrow(),
            &mut preset_store.borrow_mut(),
        )),
        preset_store: preset_store.clone(),
    });
}

fn push_settings_snapshot(
    webview: &SettingsView,
    revision: u64,
    config: &config::Config,
    runtime: &AdvancedRuntimeStatus,
    presets: &PresetView,
) {
    let json = settings_snapshot_json(revision, config, runtime, presets);
    webview.call("applySnapshot", &json);
}

/// The full settings-page snapshot payload. Factored out of the push so
/// `--dump-settings-snapshot` can feed a headless browser the real shape.
fn settings_snapshot_json(
    revision: u64,
    config: &config::Config,
    runtime: &AdvancedRuntimeStatus,
    presets: &PresetView,
) -> String {
    let plate = &config.surfaces.plate;
    let tooltip = &config.surfaces.tooltip;
    let payload = serde_json::json!({
        "revision": revision,
        "config": config,
        // Names only: the page lists them and never reads a preset's settings.
        // Shipping the whole store here is what made this payload 80% presets
        // back when they lived in the config.
        "presets": presets.rows,
        "presets_dir": presets.dir,
        "baseline": presets.baseline,
        "runtime": runtime,
        "settings_surface": {
            "width": config.settings_window.width,
            "height": config.settings_window.height,
            "min_width": settings_surface::MIN_WIDTH,
            "min_height": settings_surface::MIN_HEIGHT,
            "radius": settings_surface::RADIUS,
            "cubic_k": plate.k,
        },
        "surface_contract": {
            "plate": {
                "client_radius": plate.radius,
                "blur_radius": plate.blur_radius,
                "blur_compensation": plate.blur_radius - plate.radius,
                "blur_mask_inset": plate.blur_mask_inset(),
                "cubic_k": plate.k,
                "squircle_exponent": plate.squircle_exponent(),
            },
            "tooltip": {
                "body_radius": tooltip.effective_radius(),
                "dual_radius": tooltip.radius,
                "glass_radius": tooltip.glass_radius,
                "cubic_k": tooltip.k,
                "squircle_exponent": tooltip.squircle_exponent(),
                "outline_style": tooltip.outline_style,
                "arrow_height": tooltip.arrow_height,
                "arrow_half": tooltip.arrow_half,
                "shoulder": tooltip.shoulder,
                "tip_radius": tooltip.tip_radius,
                "inset": tooltip.inset,
                "feather": tooltip.feather,
            },
            "settings": {
                "width": config.settings_window.width,
                "height": config.settings_window.height,
                "radius": settings_surface::RADIUS,
                "cubic_k": plate.k,
            },
        },
    });
    serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into())
}

/// Updates-section status: which build is running and how the source tree
/// relates to it. Everything here is local — no network, no privileged steps;
/// pacman -U stays a manual copy-paste command in the UI.
#[derive(Clone, serde::Serialize)]
struct UpdatesStatus {
    version: &'static str,
    profile: &'static str,
    /// "pacman" when the running binary is owned by a pacman package,
    /// "aur" when an AUR package built it, "source" when it runs from its
    /// checkout's target/, else "script" (scripts/install.sh) — picks which
    /// update command the UI offers.
    install: &'static str,
    /// The prefix a "script" install went to (/usr/local unless chosen).
    prefix: Option<String>,
    /// The AUR package of an "aur" install (surfboard or surfboard-git).
    package: Option<&'static str>,
    /// Running binary mtime (same source of truth as `build_marker()`).
    built_ms: Option<u64>,
    source: Option<SourceStatus>,
}

#[derive(Clone, serde::Serialize)]
struct SourceStatus {
    path: &'static str,
    head_hash: String,
    head_subject: String,
    head_ms: u64,
    dirty: bool,
    /// The running binary predates the source tree's HEAD commit.
    build_behind: bool,
}

fn binary_built_ms() -> Option<u64> {
    std::env::current_exe()
        .and_then(|path| path.metadata())
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|since| since.as_millis() as u64)
}

/// The AUR package that built this binary: its PKGBUILD exports
/// SURFBOARD_AUR_PACKAGE (packaging/aur). It updates through an AUR helper.
const AUR_PACKAGE: Option<&str> = option_env!("SURFBOARD_AUR_PACKAGE");

/// The checkout this binary was compiled from, for the Updates page. None in
/// an AUR build: its build tree is an AUR helper's cache (a git clone, for
/// surfboard-git), not a checkout to update from, and the path stays out of
/// the binary.
const SOURCE_TREE: Option<&str> = match AUR_PACKAGE {
    Some(_) => None,
    None => Some(env!("CARGO_MANIFEST_DIR")),
};

/// The install kind decides the update flow, not the distro: a binary run
/// from its checkout's target/ is a dev tree (cargo + install-desktop.sh); an
/// AUR build updates through the AUR helper; a pacman-owned one updates via
/// makepkg/pacman; anything else was installed by scripts/install.sh, under
/// the prefix above its bin/.
fn install_kind(
    exe: &std::path::Path,
    aur_package: Option<&str>,
    pacman_owned: impl FnOnce() -> bool,
) -> (&'static str, Option<String>) {
    if stack_runtime::root_for(exe).1 {
        return ("source", None);
    }
    if aur_package.is_some() {
        return ("aur", None);
    }
    if pacman_owned() {
        return ("pacman", None);
    }
    let prefix = exe.parent().and_then(std::path::Path::parent).map(|prefix| prefix.display().to_string());
    ("script", prefix)
}

fn pacman_owned(exe: &std::path::Path) -> bool {
    std::process::Command::new("pacman")
        .arg("-Qo")
        .arg(exe)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Spawns git + pacman; call off the GTK thread (see spawn_updates_probe).
fn probe_updates_status() -> UpdatesStatus {
    let built_ms = binary_built_ms();
    let (install, prefix) = match std::env::current_exe() {
        Ok(exe) => install_kind(&exe, AUR_PACKAGE, || pacman_owned(&exe)),
        Err(_) => ("source", None),
    };
    UpdatesStatus {
        version: env!("CARGO_PKG_VERSION"),
        profile: if cfg!(debug_assertions) { "debug" } else { "release" },
        install,
        prefix,
        package: AUR_PACKAGE.filter(|_| install == "aur"),
        built_ms,
        source: probe_source_status(built_ms),
    }
}

/// Git state of the tree this binary was compiled from. The path is baked in
/// at compile time, so a package built elsewhere (chroot, another machine)
/// resolves to None and the UI degrades to build-stamp-only.
fn probe_source_status(built_ms: Option<u64>) -> Option<SourceStatus> {
    let path = SOURCE_TREE?;
    if !std::path::Path::new(path).join(".git").exists() {
        return None;
    }
    let head = std::process::Command::new("git")
        .args(["-C", path, "log", "-1", "--format=%h%x1f%ct%x1f%s"])
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    let head = String::from_utf8_lossy(&head.stdout).trim_end().to_string();
    let mut parts = head.splitn(3, '\u{1f}');
    let head_hash = parts.next()?.to_string();
    let head_ms = parts.next()?.parse::<u64>().ok()?.checked_mul(1000)?;
    let head_subject = parts.next().unwrap_or_default().to_string();
    let dirty = std::process::Command::new("git")
        .args(["-C", path, "status", "--porcelain"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .is_some_and(|out| !out.stdout.is_empty());
    Some(SourceStatus {
        path,
        head_hash,
        head_subject,
        head_ms,
        dirty,
        build_behind: built_ms.is_some_and(|built| built < head_ms),
    })
}

fn push_updates_status(webview: &SettingsView, status: &UpdatesStatus) {
    let json = serde_json::to_string(status).unwrap_or_else(|_| "null".into());
    webview.call("applyUpdatesStatus", &json);
}

/// Probe on a plain thread (git + stat must not stall GTK), push the result
/// back on the main context. Fired on settings Ready and Check for Updates.
fn spawn_updates_probe(webview: &SettingsView) {
    let webview = webview.clone();
    rt::spawn(async move {
        let (tx, rx) = async_channel::bounded::<UpdatesStatus>(1);
        std::thread::spawn(move || {
            let _ = tx.send_blocking(probe_updates_status());
        });
        if let Ok(status) = rx.recv().await {
            push_updates_status(&webview, &status);
        }
    });
}

fn push_advanced_status(webview: &SettingsView, runtime: &AdvancedRuntimeStatus) {
    let json = serde_json::to_string(runtime).unwrap_or_else(|_| "{}".into());
    webview.call("applyRuntimeStatus", &json);
}

#[derive(Clone, serde::Serialize)]
struct SettingsApplication {
    app_id: String,
    name: String,
    icon: Option<String>,
}

fn settings_application_catalog(
    resolver: &mut apps::Resolver,
    pins: &[Pin],
    last_ids: &[String],
    recent_files: &config::RecentFilesConfig,
) -> Vec<SettingsApplication> {
    let mut app_ids = BTreeSet::new();
    app_ids.extend(last_ids.iter().cloned());
    app_ids.extend(
        pins.iter()
            .filter_map(|pin| pin.app_id().map(str::to_string)),
    );
    app_ids.extend(recent_files.app_overrides.keys().cloned());
    app_ids
        .into_iter()
        .filter(|app_id| {
            app_id != wl::SETTINGS_APP_ID
                && !app_id.trim().is_empty()
                && recents::supports_app(app_id)
        })
        .map(|app_id| {
            let (name, icon) = resolver.meta(&app_id);
            SettingsApplication { app_id, name, icon }
        })
        .collect()
}

fn push_settings_catalog(webview: &SettingsView, applications: &[SettingsApplication]) {
    let json = serde_json::to_string(applications).unwrap_or_else(|_| "[]".into());
    webview.call("applyCatalog", &json);
}

/// Ceiling on a file the import flow will read into memory. Real presets are
/// single-digit KB; this only exists so picking the wrong file is a message.
const MAX_PRESET_FILE_BYTES: u64 = 4 * 1024 * 1024;

/// A one-line result for the Settings page's Presets section. Used for the
/// answers that have no dialog to land in: a file that could not be read, a
/// payload that is not ours, or a finished export.
fn push_preset_notice(slot: &SettingsSlot, tone: &str, text: &str) {
    let Some(session) = slot.borrow().as_ref().map(|session| session.webview.clone()) else {
        return;
    };
    let payload = serde_json::json!({ "tone": tone, "text": text });
    session.call("applyPresetNotice", &payload.to_string());
}

/// Shorten a path for a notice line the way a shell prompt would.
fn display_path(path: &std::path::Path) -> String {
    let text = path.display().to_string();
    match std::env::var_os("HOME").map(std::path::PathBuf::from) {
        Some(home) => match path.strip_prefix(&home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => text,
        },
        None => text,
    }
}

/// Fallback preset name for a file whose envelope carries none: its stem,
/// minus the `.surfboard` half of the double extension we suggest on export.
fn preset_name_from_path(path: &std::path::Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    stem.strip_suffix(".surfboard").unwrap_or(stem).to_string()
}

fn settings_changed(slot: &SettingsSlot, revision: &Cell<u64>, config: &config::Config) {
    let next = revision.get().wrapping_add(1).max(1);
    revision.set(next);
    if let Some(session) = slot.borrow().as_ref() {
        session.sync_baseline(config);
        push_settings_snapshot(
            &session.webview,
            next,
            config,
            &session.runtime.borrow(),
            &session.presets.borrow(),
        );
    }
}

/// The active preset's settings, read through the store. A free function
/// because both handles are `RefCell`s and the borrows must not overlap the
/// caller's own.
fn baseline_of(
    config: &Rc<RefCell<config::Config>>,
    store: &Rc<RefCell<presets::Store>>,
) -> config::DockSettings {
    let config = config.borrow();
    presets::baseline_settings(&config, &mut store.borrow_mut())
}

/// Write through the shared store and release its dynamic borrow before the
/// caller refreshes the cached preset view. A `RefMut` created directly in a
/// `match` scrutinee lives through the selected arm, where that refresh needs to
/// borrow the same store again.
fn save_preset(
    store: &Rc<RefCell<presets::Store>>,
    name: &str,
    settings: &config::DockSettings,
) -> Result<String, presets::StoreError> {
    store.borrow_mut().save(name, settings)
}

/// A change to the preset LIST: something was saved, imported, deleted, or the
/// folder was re-scanned. Rebuilds the cache and pushes. The baseline half
/// heals itself in `SettingsSession::sync_baseline`, so forgetting this call
/// costs a stale list, never stale changed-value dots.
fn preset_state_changed(
    slot: &SettingsSlot,
    revision: &Cell<u64>,
    config: &config::Config,
    store: &Rc<RefCell<presets::Store>>,
) {
    if let Some(session) = slot.borrow().as_ref() {
        *session.presets.borrow_mut() = PresetView::build(config, &mut store.borrow_mut());
    }
    settings_changed(slot, revision, config);
}

#[allow(clippy::too_many_arguments)]
fn apply_complete_dock_settings(
    mut settings: config::DockSettings,
    active_preset: Option<String>,
    config: &Rc<RefCell<config::Config>>,
    dock_webview: &DockView,
    plate: &SurfaceChild,
    tooltip: &SurfaceChild,
    surface_preview_tx: &async_channel::Sender<config::SurfaceSettings>,
    surface_sync_tx: &async_channel::Sender<SurfaceSyncRequest>,
    settings_slot: &SettingsSlot,
    revision: &Cell<u64>,
    visibility_manager: &DockVisibilityManager,
    popup_style: &PopupStyle,
) {
    settings.normalize();
    {
        let mut config = config.borrow_mut();
        settings.apply_to(&mut config);
        config.active_preset = active_preset;
    }

    let current = config.borrow().clone();
    popup_style.changed(&current);
    sync_surface_helpers(plate, tooltip, &current.surfaces);
    sync_layout_helper(plate, &current.layout);
    surface_send(plate, &format!("mode {}", current.dock_mode));
    let _ = surface_preview_tx.try_send(current.surfaces.clone());
    let _ = surface_sync_tx.try_send(SurfaceSyncRequest::from_config(&current));
    push_surface_settings(dock_webview, &current.surfaces);
    push_layout_settings(dock_webview, &current.layout);
    push_behavior_settings(dock_webview, &current.behavior);
    push_thumbs_config(dock_webview, &current);
    push_recent_files_config(dock_webview, &current.recent_files);
    push_menu_settings(dock_webview, &current.menus);
    push_stack_defaults(dock_webview, &current.stacks.new_pins);
    send_dock_mode(dock_webview, current.dock_mode);
    visibility_manager.apply_settings();
    config::save(&current);
    settings_changed(settings_slot, revision, &current);
}

#[allow(clippy::too_many_arguments)]
fn apply_surface_settings(
    mut next: config::SurfaceSettings,
    config: &Rc<RefCell<config::Config>>,
    dock_webview: &DockView,
    plate: &SurfaceChild,
    tooltip: &SurfaceChild,
    surface_preview_tx: &async_channel::Sender<config::SurfaceSettings>,
    settings_slot: &SettingsSlot,
    revision: &Cell<u64>,
    popup_style: &PopupStyle,
) -> config::SurfaceSettings {
    next.normalize();
    config.borrow_mut().surfaces = next.clone();
    // A popup matching the plate repaints with it (and its tooltip inset).
    popup_style.changed(&config.borrow());
    sync_surface_helpers(plate, tooltip, &next);
    let _ = surface_preview_tx.try_send(next.clone());
    push_surface_settings(dock_webview, &next);
    settings_changed(settings_slot, revision, &config.borrow());
    next
}

fn persist_surface_settings(
    config: &Rc<RefCell<config::Config>>,
    surface_sync_tx: &async_channel::Sender<SurfaceSyncRequest>,
    settings: &config::SurfaceSettings,
) {
    config::save(&config.borrow());
    let _ = surface_sync_tx.try_send(SurfaceSyncRequest {
        settings: settings.clone(),
        docked: config.borrow().dock_mode.is_docked(),
        popup_radius: config.borrow().window_previews.corner_radius,
    });
}

fn apply_layout_settings(
    mut next: config::LayoutSettings,
    config: &Rc<RefCell<config::Config>>,
    dock_webview: &DockView,
    settings_slot: &SettingsSlot,
    revision: &Cell<u64>,
    visibility_manager: &DockVisibilityManager,
) -> config::LayoutSettings {
    next.normalize();
    config.borrow_mut().layout = next.clone();
    push_layout_settings(dock_webview, &next);
    visibility_manager.refresh_obstruction();
    // The floating margin participates in the non-reserving tooltip offset.
    visibility_manager.push_tooltip_zone();
    settings_changed(settings_slot, revision, &config.borrow());
    next
}

fn persist_layout_settings(config: &Rc<RefCell<config::Config>>) {
    config::save(&config.borrow());
}

fn apply_behavior_settings(
    mut next: config::BehaviorSettings,
    config: &Rc<RefCell<config::Config>>,
    dock_webview: &DockView,
    settings_slot: &SettingsSlot,
    revision: &Cell<u64>,
    visibility_manager: &DockVisibilityManager,
) {
    next.normalize();
    config.borrow_mut().behavior = next.clone();
    push_behavior_settings(dock_webview, &next);
    visibility_manager.apply_settings();
    settings_changed(settings_slot, revision, &config.borrow());
}

fn persist_behavior_settings(config: &Rc<RefCell<config::Config>>) {
    config::save(&config.borrow());
}

fn apply_window_preview_settings(
    mut next: config::WindowPreviewSettings,
    config: &Rc<RefCell<config::Config>>,
    dock_webview: &DockView,
    settings_slot: &SettingsSlot,
    revision: &Cell<u64>,
    popup_style: &PopupStyle,
) -> config::WindowPreviewSettings {
    next.normalize();
    config.borrow_mut().window_previews = next.clone();
    popup_style.changed(&config.borrow());
    push_thumbs_config(dock_webview, &config.borrow());
    settings_changed(settings_slot, revision, &config.borrow());
    next
}

fn apply_stack_settings(
    patch: &config::stacks::StackSettingsPatch,
    config: &Rc<RefCell<config::Config>>,
    dock_webview: &DockView,
    settings_slot: &SettingsSlot,
    revision: &Cell<u64>,
) {
    {
        let mut config = config.borrow_mut();
        let plate = config.surfaces.plate.clone();
        config.stacks.apply_patch(patch, &plate);
    }
    push_stack_defaults(dock_webview, &config.borrow().stacks.new_pins);
    settings_changed(settings_slot, revision, &config.borrow());
}

/// Saves, and rewrites the kwinrc thumbnailer row when the popup's corner
/// radius moved since it was last written (`synced_radius`); size commits
/// alone never reconfigure the effect.
fn persist_window_preview_settings(
    config: &Rc<RefCell<config::Config>>,
    surface_sync_tx: &async_channel::Sender<SurfaceSyncRequest>,
    synced_radius: &Cell<f64>,
) {
    config::save(&config.borrow());
    let radius = config.borrow().window_previews.corner_radius;
    if synced_radius.replace(radius) != radius {
        let _ = surface_sync_tx.try_send(SurfaceSyncRequest::from_config(&config.borrow()));
    }
}

fn apply_files_menu_settings(
    patch: &config::FilesMenuSettingsPatch,
    config: &Rc<RefCell<config::Config>>,
    dock_webview: &DockView,
    settings_slot: &SettingsSlot,
    revision: &Cell<u64>,
) {
    config.borrow_mut().apply_files_menu_patch(patch);
    push_recent_files_config(dock_webview, &config.borrow().recent_files);
    push_menu_settings(dock_webview, &config.borrow().menus);
    settings_changed(settings_slot, revision, &config.borrow());
}

fn persist_files_menu_settings(config: &Rc<RefCell<config::Config>>) {
    config::save(&config.borrow());
}

fn normalized_override_app_id(app_id: &str) -> Option<String> {
    let app_id = app_id.trim();
    (!app_id.is_empty() && app_id.len() <= 255 && !app_id.chars().any(char::is_control))
        .then(|| app_id.to_string())
}

fn push_matched_tasks(
    webview: &DockView,
    tasks: &[wl::Task],
    pins: &[Pin],
    last_json: &RefCell<String>,
    force: bool,
) {
    let matcher = pins::PinMatcher::new(pins);
    let tasks: Vec<pins::TaskDto<'_>> = tasks
        .iter()
        .map(|task| pins::TaskDto::new(task, &matcher))
        .collect();
    let json = serde_json::to_string(&tasks).unwrap_or_else(|_| "[]".into());
    if !force && *last_json.borrow() == json {
        return;
    }
    *last_json.borrow_mut() = json.clone();
    push_tasks(webview, &json);
}

/// Point KWin's minimize/restore animation at our dock icons: for each live window
/// whose app has a known dock-icon rect, set that rect (relative to the invisible
/// anchor surface) as the window's taskbar geometry. No-op until the anchor
/// surface has been published by the wl thread.
fn apply_min_geoms(
    anchor: &Option<WlSurface>,
    proxies: &HashMap<String, OrgKdePlasmaWindow>,
    geoms: &HashMap<String, (i32, i32, i32, i32)>,
    conn: &Connection,
) {
    let Some(anchor) = anchor else { return };
    for (uuid, proxy) in proxies {
        let Some(&(x, y, w, h)) = geoms.get(uuid) else {
            continue;
        };
        proxy.set_minimized_geometry(
            anchor,
            x.max(0) as u32,
            y.max(0) as u32,
            w.max(1) as u32,
            h.max(1) as u32,
        );
    }
    let _ = conn.flush();
}

/// Pin what was dropped on the dock or picked with a stack's Add to Dock, and
/// push the new pin list when it changed.
#[allow(clippy::too_many_arguments)]
fn pin_external(
    webview: &DockView,
    resolver: &RefCell<apps::Resolver>,
    pins: &RefCell<Vec<Pin>>,
    tasks: &[wl::Task],
    last_json: &RefCell<String>,
    defaults: &config::stacks::PinDefaults,
    uris: &[String],
    at: Option<usize>,
) -> Result<pinning::PinBatch, pinning::PinError> {
    // What can be pinned is; the rest are named in one notification.
    let (result, refused) = pinning::pin_available(uris, &mut pins.borrow_mut(), at, defaults)?;
    if !refused.is_empty() {
        eprintln!("[pin-drop] refused {} of {}", refused.len(), uris.len());
        notify::action_error(pinning::REFUSED, &pinning::refusal_notice(&refused));
    }
    if result.changed() {
        send_pin_state(
            webview,
            &mut resolver.borrow_mut(),
            &pins.borrow(),
            tasks,
            last_json,
            false,
        );
    }
    Ok(result)
}

/// Tell the frontend how a drop resolved: stable ids of newly-created pins, and
/// app ids that were already pinned (so it can flash them).
fn send_drop_result(webview: &DockView, added_pin_ids: &[String], already: &[String]) {
    let added_json = serde_json::to_string(added_pin_ids).unwrap_or_else(|_| "[]".into());
    let already_json = serde_json::to_string(already).unwrap_or_else(|_| "[]".into());
    webview.call("dropResult", &format!("{added_json}, {already_json}"));
}

/// The same for a stack's Add to Dock, which holds no drop gap: the tiles to
/// flash when the app was already pinned.
fn send_pin_result(webview: &DockView, already: &[String]) {
    let already_json = serde_json::to_string(already).unwrap_or_else(|_| "[]".into());
    webview.call("pinResult", &already_json);
}

/// Ship presentation/action metadata for any app_id the frontend hasn't seen yet
/// (additive; `sent` remembers what's already gone across). This keeps the fat
/// base64 icons OFF the per-window update path — they cross the bridge once per
/// app_id, not on every window event during a launch burst.
fn send_app_meta(
    webview: &DockView,
    resolver: &mut apps::Resolver,
    sent: &mut HashSet<String>,
    ids: &[String],
) {
    let mut fresh = serde_json::Map::new();
    for id in ids {
        if id.is_empty() || sent.contains(id) {
            continue;
        }
        let (name, icon) = resolver.meta(id);
        let desktop_actions: Vec<pins::DesktopActionDto> = resolver
            .desktop_actions(id)
            .into_iter()
            .map(|(id, label, icon)| pins::DesktopActionDto { id, label, icon })
            .collect();
        let is_file_manager = resolver.is_file_manager(id);
        let single_main_window = resolver.single_main_window(id);
        fresh.insert(
            id.clone(),
            serde_json::json!({
                "name": name,
                "icon": icon,
                "desktop_actions": desktop_actions,
                "is_file_manager": is_file_manager,
                "single_main_window": single_main_window,
            }),
        );
        sent.insert(id.clone());
    }
    if fresh.is_empty() {
        return;
    }
    let json =
        serde_json::to_string(&serde_json::Value::Object(fresh)).unwrap_or_else(|_| "{}".into());
    webview.call_icons("setAppMeta", &json);
}

/// Push the (enriched) pin list into the frontend: stored pin fields joined with
/// resolved presentation. App-kind pins derive name/icon from their app_id; other
/// kinds (later) carry their own — for now non-app pins get empty meta.
/// What a pin shows without the user's overrides: its app's name and icon,
/// or its folder's name and the icon Dolphin shows for it.
fn derived_presentation(resolver: &mut apps::Resolver, pin: &Pin) -> (String, Option<String>) {
    match (pin.app_id(), pin.folder_path()) {
        (Some(app_id), _) => resolver.meta(app_id),
        (None, Some(folder)) => folder_icon::presentation(resolver, folder),
        (None, None) => (String::new(), None),
    }
}

fn send_pins(webview: &DockView, resolver: &mut apps::Resolver, pins: &[Pin]) {
    let list: Vec<PinDto> = pins
        .iter()
        .map(|p| {
            let app_id = p.app_id().map(str::to_string);
            let (derived_name, derived_icon) = derived_presentation(resolver, p);
            let desktop_actions = app_id
                .as_deref()
                .map(|app_id| {
                    resolver
                        .desktop_actions(app_id)
                        .into_iter()
                        .map(|(id, label, icon)| pins::DesktopActionDto { id, label, icon })
                        .collect()
                })
                .unwrap_or_default();
            // A stored override wins. Corrupt/stale external config falls back to
            // the derived icon but carries its error to the editor instead of
            // silently pretending the override worked.
            let name = p
                .name
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(derived_name);
            let (icon, icon_error) = match &p.icon {
                Some(ov) => match resolver.resolve_icon_override(ov.src.as_str(), &ov.value) {
                    Ok(icon) => (Some(icon), None),
                    Err(error) => (derived_icon, Some(error)),
                },
                None => (derived_icon, None),
            };
            let is_file_manager = app_id
                .as_deref()
                .map(|a| resolver.is_file_manager(a))
                .unwrap_or(false);
            let single_main_window = app_id
                .as_deref()
                .map(|a| resolver.single_main_window(a))
                .unwrap_or(false);
            let launch_exec = app_id.as_deref().and_then(|app_id| {
                let identity = apps::entry_identity(app_id);
                identity.launch_exec_alias(app_id).map(str::to_string)
            });
            PinDto {
                stack: p.folder_path().map(|_| p.stack.unwrap_or_default()),
                folder_path: p.folder_path().map(str::to_string),
                id: p.id.clone(),
                kind: p.kind.clone(),
                app_id,
                name,
                icon,
                desktop_actions,
                is_file_manager,
                single_main_window,
                name_override: p.name.clone(),
                icon_override: p.icon.clone(),
                icon_error,
                match_spec: p.match_spec.clone(),
                launch_timeout_ms: p.launch_timeout_ms(),
                launch_exec,
            }
        })
        .collect();
    let json = serde_json::to_string(&list).unwrap_or_else(|_| "[]".into());
    webview.call_icons("setPins", &json);
}

fn send_pin_state(
    webview: &DockView,
    resolver: &mut apps::Resolver,
    pins: &[Pin],
    tasks: &[wl::Task],
    last_json: &RefCell<String>,
    force_tasks: bool,
) {
    send_pins(webview, resolver, pins);
    push_matched_tasks(webview, tasks, pins, last_json, force_tasks);
}

/// Refresh externally editable dock content before restarting the dock surface.
/// Only a successfully decoded pin store replaces the live layout; resolver
/// caches are reset either way so changed desktop files and icon sources are
/// picked up. The surface's Ready handshake then rehydrates pins, tasks,
/// settings, and provider snapshots while the native helpers remain resident.
fn reload_dock_webview(
    webview: &DockView,
    tooltip: &SurfaceChild,
    pins: &Rc<RefCell<Vec<Pin>>>,
    resolver: &Rc<RefCell<apps::Resolver>>,
) {
    match pins::load_checked() {
        Ok(refreshed) => {
            let count = refreshed.len();
            *pins.borrow_mut() = refreshed;
            eprintln!("[reload] refreshed {count} pin(s) from disk");
        }
        Err(error) => {
            eprintln!(
                "[reload] {error}; keeping {} live pin(s)",
                pins.borrow().len()
            );
        }
    }
    *resolver.borrow_mut() = apps::Resolver::new();
    // The old page cannot send its normal pointer-leave message once reload
    // starts. Hide the active bubble explicitly; the resident helper itself is
    // deliberately retained.
    surface_send(tooltip, "tooltip 0 0 1 1 0 _");
    webview.reload();
}

fn service_command(verb: &str) -> std::process::Command {
    let mut command = std::process::Command::new("systemctl");
    command.args(["--user", "--no-block", verb, "surfboard.service"]);
    command
}

/// Queue the restart outside GTK's main thread. The systemd unit's default
/// control-group kill mode replaces the host and every resident helper as one
/// lifecycle, while --no-block avoids waiting on the very service being stopped.
fn restart_surfboard_service() {
    run_service_command("restart", "Couldn't restart Surfboard");
}

/// Quit Dock: stop the whole service (host and helpers, as a restart does).
/// Exiting the host alone would not do: the unit restarts on failure. The
/// graphical session starts it again at the next login.
fn quit_surfboard_service() {
    run_service_command("stop", "Couldn't quit Surfboard");
}

fn run_service_command(verb: &'static str, summary: &'static str) {
    std::thread::spawn(move || {
        let error = match service_command(verb).status() {
            Ok(status) if status.success() => return,
            Ok(status) => format!("systemctl exited with {status}."),
            Err(error) => format!("systemctl could not run: {error}."),
        };
        eprintln!("[{verb}] {error}");
        rt::invoke(move || {
            notify::action_error(summary, &error);
        });
    });
}

#[cfg(test)]
mod folder_presentation_tests {
    use super::*;

    #[test]
    fn folder_pins_edit_with_the_folders_name_and_icon() {
        let root =
            std::env::temp_dir().join(format!("surfboard-folder-edit-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut pin = pins::folder_pin(root.to_str().unwrap());
        pin.id = "folder".into();
        let mut resolver = apps::Resolver::new();
        let name = root.file_name().unwrap().to_str().unwrap().to_string();
        let (derived_name, derived_icon) = derived_presentation(&mut resolver, &pin);
        assert_eq!(derived_name, name);
        assert!(derived_icon
            .as_deref()
            .is_some_and(|icon| icon.starts_with("file:///")));

        let spec = |pin: &Pin, resolver: &mut apps::Resolver| {
            dialog_spec_for_pin(
                std::slice::from_ref(pin),
                resolver,
                "folder",
                "t",
                0.0,
                0.0,
                "name",
            )
            .unwrap()
        };
        let plain = spec(&pin, &mut resolver);
        assert_eq!(plain["title"], format!("Edit \u{201c}{name}\u{201d}"));
        assert_eq!(plain["fields"][0]["value"], name.as_str());
        assert_eq!(plain["fields"][0]["placeholder"], name.as_str());
        // The dialog previews the icon file by its path.
        assert_eq!(
            plain["fields"][1]["defaultPreview"],
            dialog_icon(derived_icon.clone().unwrap()).as_str()
        );
        assert!(plain["fields"][1]["defaultPreview"].as_str().unwrap().starts_with('/'));
        // A custom name is edited; the folder's own stays the placeholder.
        pin.name = Some("Inbox".into());
        let renamed = spec(&pin, &mut resolver);
        assert_eq!(renamed["fields"][0]["value"], "Inbox");
        assert_eq!(renamed["fields"][0]["placeholder"], name.as_str());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod install_kind_tests {
    use super::install_kind;
    use std::path::Path;

    #[test]
    fn the_update_flow_follows_how_the_running_binary_was_installed() {
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dev = checkout.join("target/release/surfboard");
        assert_eq!(install_kind(&dev, None, || panic!("a dev tree never asks pacman")), ("source", None));
        assert_eq!(install_kind(Path::new("/usr/bin/surfboard"), None, || true), ("pacman", None));
        assert_eq!(
            install_kind(Path::new("/usr/bin/surfboard"), Some("surfboard-git"), || panic!("an AUR build never asks pacman")),
            ("aur", None)
        );
        assert_eq!(
            install_kind(Path::new("/usr/local/bin/surfboard"), None, || false),
            ("script", Some("/usr/local".to_string()))
        );
        assert_eq!(
            install_kind(Path::new("/home/user/.local/bin/surfboard"), None, || false),
            ("script", Some("/home/user/.local".to_string()))
        );
    }
}

#[cfg(test)]
mod maintenance_action_tests {
    use super::service_command;

    #[test]
    fn restart_targets_the_complete_user_service_without_blocking() {
        let command = service_command("restart");
        assert_eq!(command.get_program(), "systemctl");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["--user", "--no-block", "restart", "surfboard.service"]
        );
    }

    #[test]
    fn quit_stops_the_complete_user_service_without_blocking() {
        let command = service_command("stop");
        assert_eq!(command.get_program(), "systemctl");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["--user", "--no-block", "stop", "surfboard.service"]
        );
    }
}

/// Name, icon and stack-setting changes from the dock's menus say something
/// only when they fail.
fn report_pin_change(summary: &str, error: Option<&str>) {
    if let Some(error) = error {
        notify::action_error(summary, error);
    }
}

fn send_match_result(webview: &DockView, id: &str, error: Option<&str>) {
    let payload = serde_json::json!({ "id": id, "error": error });
    let json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into());
    webview.call("matchResult", &json);
}

/// True when a live resident menu helper (existing or freshly spawned) holds
/// the slot. Each spawn gets a reader thread that forwards the helper's
/// one-line-per-closed-menu reports ({"token","id"}) to
/// window.__dock.menuResult(id, token); the frontend's token guard drops
/// reports from superseded menus, and a report whose token matches the menu
/// currently on screen clears `menu_open` (the visibility manager's
/// keep-revealed signal). While a menu is open, {"token","zone"} lines go to
/// window.__dock.menuZone(zone, token) instead: the spans it covers in the
/// tooltip band. A helper that exits with a menu open sends no result, so the
/// reader reports that menu closed itself.
fn ensure_menu_helper(
    webview: &DockView,
    menu_helper: &Rc<RefCell<Option<std::process::Child>>>,
    menu_open: &Rc<RefCell<Option<String>>>,
) -> bool {
    use std::process::Stdio;
    use std::sync::atomic::{AtomicU64, Ordering};
    // Numbers each spawn, so a reader can tell whether its process is still
    // the current helper when it exits.
    static SPAWNS: AtomicU64 = AtomicU64::new(0);

    {
        let mut slot = menu_helper.borrow_mut();
        if let Some(child) = slot.as_mut() {
            match child.try_wait() {
                Ok(None) => return true,
                Ok(Some(status)) => {
                    eprintln!("[menu] helper exited with {status}; respawning");
                    *slot = None;
                }
                Err(error) => {
                    eprintln!("[menu] helper state check failed: {error}; respawning");
                    if let Some(mut child) = slot.take() {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                }
            }
        }
    }
    let Some(path) = menu_bin_path() else {
        eprintln!("[menu] could not locate surfboard-menu binary");
        return false;
    };
    let mut child = match std::process::Command::new(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            eprintln!("[menu] spawn {path:?} failed: {error}");
            return false;
        }
    };

    let spawn = SPAWNS.fetch_add(1, Ordering::Relaxed) + 1;
    let stdout = child.stdout.take();
    let (tx, rx) = async_channel::unbounded::<String>();
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader};
        if let Some(stdout) = stdout {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send_blocking(line).is_err() {
                    break;
                }
            }
        }
    });
    {
        let webview = webview.clone();
        let menu_open = menu_open.clone();
        rt::spawn(async move {
            while let Ok(line) = rx.recv().await {
                let Ok(report) = serde_json::from_str::<serde_json::Value>(&line) else {
                    eprintln!("[menu] unparseable helper report: {line}");
                    continue;
                };
                // Not a result: the menu is still open, covering these spans.
                if let Some(args) = menu_zone_args(&report) {
                    hover_debug(&format!("menu zone {line}"));
                    webview.call("menuZone", &args);
                    continue;
                }
                let id = report.get("id").and_then(|v| v.as_str()).unwrap_or_default();
                let token = report
                    .get("token")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                hover_debug(&format!("menu report id={id:?} token={token}"));
                {
                    let mut open = menu_open.borrow_mut();
                    if open.as_deref() == Some(token) {
                        *open = None;
                    }
                }
                let id_json = serde_json::to_string(id).unwrap_or_else(|_| "\"\"".into());
                let token_json = serde_json::to_string(token).unwrap_or_else(|_| "\"\"".into());
                webview.call("menuResult", &format!("{id_json}, {token_json}"));
            }
            // helper gone (EOF): whatever menu it showed died with it, and no
            // result line will come for it.
            let lost = menu_lost_with_helper(
                SPAWNS.load(Ordering::Relaxed),
                spawn,
                &mut menu_open.borrow_mut(),
            );
            if let Some(token) = lost {
                eprintln!("[menu] helper exited with a menu open; closing it in the dock");
                report_menu_lost(&webview, &token);
            }
        });
    }
    *menu_helper.borrow_mut() = Some(child);
    true
}

/// Show one right-click menu: a spec line to the resident helper (respawned on
/// demand if it died). The helper supersedes any menu it already has open.
fn show_native_menu(
    webview: &DockView,
    spec: &serde_json::Value,
    menu_helper: &Rc<RefCell<Option<std::process::Child>>>,
    menu_open: &Rc<RefCell<Option<String>>>,
) {
    use std::io::Write;
    let spec_line = serde_json::to_string(spec).unwrap_or_else(|_| "{}".into());
    let token = spec
        .get("token")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    // A write failure means the helper died since we last checked: drop the
    // dead handle and retry once on a fresh spawn.
    for _ in 0..2 {
        if !ensure_menu_helper(webview, menu_helper, menu_open) {
            report_menu_lost(webview, &token); // spawn failure already logged
            menu_unavailable();
            return;
        }
        let delivered = menu_helper
            .borrow_mut()
            .as_mut()
            .and_then(|child| child.stdin.as_mut())
            .map(|stdin| writeln!(stdin, "{spec_line}").and_then(|_| stdin.flush()).is_ok())
            .unwrap_or(false);
        if delivered {
            hover_debug(&format!("menu spec delivered token={token}"));
            *menu_open.borrow_mut() = Some(token);
            return;
        }
        if let Some(mut child) = menu_helper.borrow_mut().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    eprintln!("[menu] helper is unreachable; menu dropped");
    report_menu_lost(webview, &token);
    menu_unavailable();
}

fn menu_unavailable() {
    notify::action_error(
        "Couldn't show the menu",
        "Surfboard's menu helper (surfboard-menu) is missing or could not start.",
    );
}

/// The menu a helper process took with it: the open token, when the exiting
/// process is still the current helper. One replaced after a failed write can
/// exit after the next menu opened; that menu is not its to close.
fn menu_lost_with_helper(current: u64, exiting: u64, open: &mut Option<String>) -> Option<String> {
    if current != exiting {
        return None;
    }
    open.take()
}

/// Close a menu in the dock that no helper will report on (it died, or never
/// got the spec): the empty-id result a dismissal sends, so the frontend's
/// token guard still applies.
fn report_menu_lost(webview: &DockView, token: &str) {
    let token_json = serde_json::to_string(token).unwrap_or_else(|_| "\"\"".into());
    webview.call("menuResult", &format!("\"\", {token_json}"));
}

/// Ask the resident helper to close the open menu, if any. The helper answers
/// with an empty-id report, which clears `menu_open` and (token permitting)
/// closes the frontend's menu state; with no menu open it is a no-op.
fn dismiss_native_menu(menu_helper: &Rc<RefCell<Option<std::process::Child>>>) {
    use std::io::Write;
    if let Some(child) = menu_helper.borrow_mut().as_mut() {
        if let Some(stdin) = child.stdin.as_mut() {
            let _ = writeln!(stdin, "{}", r#"{"op":"dismiss"}"#).and_then(|_| stdin.flush());
        }
    }
}

/// Locate the context-menu companion (sibling in dev, libexec when packaged).
fn menu_bin_path() -> Option<std::path::PathBuf> {
    paths::helper("surfboard-menu")
}

/// Validate + persist a pin's name/icon override. Shared by `SetPresentation`
/// (the frontend's reset-name / reset-icon / reload-icon menu actions, and
/// legacy callers) and the dialog's `submit` path: `icon_input` is the FINAL
/// override the caller wants (`None` clears it) — pass the pin's own current
/// override through to leave it untouched. `validate_icon` forces
/// resolution even when the icon target is unchanged from the current one;
/// it always runs when the target genuinely differs, regardless of the flag.
fn apply_presentation(
    pins: &Rc<RefCell<Vec<Pin>>>,
    resolver: &Rc<RefCell<apps::Resolver>>,
    id: &str,
    name: Option<&str>,
    icon_input: Option<(&str, &str)>,
    validate_icon: bool,
) -> Result<(), String> {
    let (name, icon) = pins::normalize_presentation(name, icon_input)?;
    let (current_icon, derived_name) = pins
        .borrow()
        .iter()
        .find(|pin| pin.id == id)
        .map(|pin| {
            let derived = derived_presentation(&mut resolver.borrow_mut(), pin).0;
            (pin.icon.clone(), (!derived.is_empty()).then_some(derived))
        })
        .ok_or_else(|| "Pin no longer exists".to_string())?;
    let name = pins::canonicalize_name_override(name, derived_name.as_deref());
    if validate_icon || icon != current_icon {
        if let Some(spec) = &icon {
            resolver
                .borrow_mut()
                .resolve_icon_override(spec.src.as_str(), &spec.value)?;
        }
    }
    let mut p = pins.borrow_mut();
    let pin = p.iter_mut().find(|pin| pin.id == id).unwrap();
    pin.name = name;
    pin.icon = icon;
    pins::save(&p);
    Ok(())
}

/// The dialog session currently open: unlike the menu (whose result the
/// frontend interprets), the host owns the whole validate -> persist loop, so
/// this also carries what the open card is deciding.
struct DialogFlow {
    token: String,
    kind: DialogKind,
}

/// Which flow the open card belongs to. The helper is one field-driven
/// surface (docs/unified-dialog.md) and stays unaware of these; only the
/// host's submit handling differs per variant.
#[derive(Clone)]
enum DialogKind {
    /// Editing one pin's name and icon.
    EditPin { pin_id: String },
    /// Naming a preset being imported from a file. The payload is already
    /// decoded and normalized — only its name is still in question, so it
    /// rides along until the user commits to one. Boxed: a whole
    /// `DockSettings` inline would make every `DialogFlow` that big.
    ImportPreset {
        settings: Box<config::DockSettings>,
        pins: Option<pins::PreparedPinImport>,
    },
    /// Confirming the deletion of a saved preset. Nothing has happened yet:
    /// the row is still there and only goes when this comes back accepted.
    DeletePreset { name: String },
}

/// Unique per-open token (docs/unified-dialog.md protocol): echoed back on
/// every helper report so a stale result from a superseded or already-closed
/// dialog can be told apart from the live one.
fn next_dialog_token() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("d-{nanos:x}{counter:x}")
}

/// Compose the surfboard-dialog spec for editing one pin's presentation. Icon
/// preview/fallback mirrors `send_pins`: an override wins, a broken override
/// still shows the derived icon (the raw override itself, valid or not,
/// still goes out as `override` so the dialog can offer it back).
fn dialog_spec_for_pin(
    pins: &[Pin],
    resolver: &mut apps::Resolver,
    id: &str,
    token: &str,
    offset_x: f64,
    bottom: f64,
    focus: &str,
) -> Option<serde_json::Value> {
    let pin = pins.iter().find(|pin| pin.id == id)?;
    let (derived_name, derived_icon) = derived_presentation(resolver, pin);
    let name_value = pin
        .name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| derived_name.clone());
    let preview = match &pin.icon {
        Some(ov) => resolver
            .resolve_icon_override(ov.src.as_str(), &ov.value)
            .ok()
            .or_else(|| derived_icon.clone()),
        None => derived_icon.clone(),
    };
    let override_json = match &pin.icon {
        Some(ov) => serde_json::json!({ "src": ov.src.as_str(), "value": ov.value }),
        None => serde_json::Value::Null,
    };
    Some(serde_json::json!({
        "token": token,
        "offsetX": offset_x,
        "bottom": bottom,
        "title": format!("Edit \u{201c}{name_value}\u{201d}"),
        "focus": focus,
        "okLabel": "Save",
        "cancelLabel": "Cancel",
        "fields": [
            {
                "type": "text",
                "id": "name",
                "label": "Name",
                "value": name_value,
                "placeholder": derived_name,
            },
            {
                "type": "icon",
                "id": "icon",
                "label": "Icon",
                "preview": preview.map(dialog_icon),
                "defaultPreview": derived_icon.map(dialog_icon),
                "override": override_json,
            },
        ],
    }))
}

/// An icon for the edit dialog's preview: a file URL as its plain path, which
/// the dialog loads as a file (SVG at the device ratio, apps.rs); a pasted
/// data URL as is.
fn dialog_icon(icon: String) -> String {
    match apps::file_url_path(&icon) {
        Some(path) => path.to_string_lossy().into_owned(),
        None => icon,
    }
}

/// Map a dialog `submit` report's `values` onto `apply_presentation`. An
/// untouched icon field (`{"changed":false}`) echoes the pin's current
/// override straight through with no revalidation; a real edit (`changed`)
/// always forces resolution, matching docs/unified-dialog.md's submit
/// contract.
fn apply_dialog_submit(
    pins: &Rc<RefCell<Vec<Pin>>>,
    resolver: &Rc<RefCell<apps::Resolver>>,
    pin_id: &str,
    values: &serde_json::Value,
) -> Result<(), String> {
    let name = values.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let icon_report = values.get("icon");
    let changed = icon_report
        .and_then(|v| v.get("changed"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let icon_owned: Option<(String, String)> = if changed {
        match icon_report.and_then(|v| v.get("icon")) {
            None | Some(serde_json::Value::Null) => None,
            Some(icon_value) => {
                let src = icon_value
                    .get("src")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let value = icon_value
                    .get("value")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                Some((src, value))
            }
        }
    } else {
        pins.borrow()
            .iter()
            .find(|pin| pin.id == pin_id)
            .and_then(|pin| pin.icon.as_ref())
            .map(|ov| (ov.src.as_str().to_string(), ov.value.clone()))
    };
    let icon_input = icon_owned
        .as_ref()
        .map(|(src, value)| (src.as_str(), value.as_str()));
    apply_presentation(pins, resolver, pin_id, Some(name), icon_input, changed)
}

/// The dialog helper plus everything its flows validate against.
///
/// Bundled rather than passed around because two script-message closures open
/// dialogs (the dock page edits pins, the settings page imports presets) and
/// one reader thread has to serve every flow from a single place. The helper
/// itself is lazy: Qt/Kvantum init (~600ms) is wasted on a session that never
/// opens a dialog, so the first `present` pays it. It is not resident: it
/// exits 20 s after its last dialog closes (dialog/main.cpp), and the next
/// `present` starts it again.
#[derive(Clone)]
struct DialogHost(Rc<DialogHostInner>);

struct DialogHostInner {
    helper: RefCell<Option<std::process::Child>>,
    /// Numbers each spawn: a reader whose helper has since been replaced
    /// must not clear the new helper's flow or take its child.
    spawns: Cell<u64>,
    /// Shared with the visibility manager, which holds the dock open while a
    /// dialog is up.
    open: Rc<RefCell<Option<DialogFlow>>>,
    /// Imports land here, and deletes are taken from here.
    presets: Rc<RefCell<presets::Store>>,
    /// The dock page: a committed pin edit pushes new pin state to it.
    webview: DockView,
    pins: Rc<RefCell<Vec<Pin>>>,
    resolver: Rc<RefCell<apps::Resolver>>,
    last_tasks: Rc<RefCell<Vec<wl::Task>>>,
    last_json: Rc<RefCell<String>>,
    config: Rc<RefCell<config::Config>>,
    settings_slot: SettingsSlot,
    settings_revision: Rc<Cell<u64>>,
}

impl DialogHost {
    #[allow(clippy::too_many_arguments)]
    fn new(
        open: Rc<RefCell<Option<DialogFlow>>>,
        presets: Rc<RefCell<presets::Store>>,
        webview: DockView,
        pins: Rc<RefCell<Vec<Pin>>>,
        resolver: Rc<RefCell<apps::Resolver>>,
        last_tasks: Rc<RefCell<Vec<wl::Task>>>,
        last_json: Rc<RefCell<String>>,
        config: Rc<RefCell<config::Config>>,
        settings_slot: SettingsSlot,
        settings_revision: Rc<Cell<u64>>,
    ) -> Self {
        Self(Rc::new(DialogHostInner {
            helper: RefCell::new(None),
            spawns: Cell::new(0),
            open,
            presets,
            webview,
            pins,
            resolver,
            last_tasks,
            last_json,
            config,
            settings_slot,
            settings_revision,
        }))
    }

    /// Open (or retarget) the edit dialog for one pin, composing its spec from
    /// authoritative pin state.
    fn open_pin_edit(&self, id: &str, offset_x: f64, bottom: f64, focus: &str) {
        let token = next_dialog_token();
        let Some(spec) = dialog_spec_for_pin(
            &self.0.pins.borrow(),
            &mut self.0.resolver.borrow_mut(),
            id,
            &token,
            offset_x,
            bottom,
            focus,
        ) else {
            eprintln!("[dialog] EditPin for unknown pin {id:?}");
            return;
        };
        self.present(
            token,
            spec,
            DialogKind::EditPin {
                pin_id: id.to_string(),
            },
        );
    }

    /// Ask what to call a preset that was just decoded from a file. `prefilled`
    /// is the auto-resolved free name; `source` is what the file itself asked
    /// for, kept as the placeholder so a collision is legible ("this wanted to
    /// be Night; Night is taken").
    fn open_preset_import(
        &self,
        source: &str,
        prefilled: &str,
        settings: config::DockSettings,
        pins: Option<pins::PreparedPinImport>,
    ) {
        let token = next_dialog_token();
        let spec = dialog_spec_for_preset_import(&token, source, prefilled, pins.as_ref());
        self.present(
            token,
            spec,
            DialogKind::ImportPreset {
                settings: Box::new(settings),
                pins,
            },
        );
    }

    /// Ask before deleting a saved preset. Presets are the only thing in the
    /// Settings window that cannot be undone or re-derived — everything else
    /// restores from a baseline — so this is the one destructive confirmation.
    fn open_preset_delete(&self, name: &str) {
        let token = next_dialog_token();
        let active = self.0.config.borrow().active_preset.as_deref() == Some(name);
        let spec = dialog_spec_for_preset_delete(&token, name, active);
        self.present(
            token,
            spec,
            DialogKind::DeletePreset {
                name: name.to_string(),
            },
        );
    }

    /// Deliver a spec to the helper, spawning or respawning it as needed. A
    /// write failure means the helper died since the health check, so the dead
    /// handle is dropped and the spec retried once on a fresh spawn.
    fn present(&self, token: String, spec: serde_json::Value, kind: DialogKind) {
        use std::io::Write;

        let line = serde_json::to_string(&spec).unwrap_or_else(|_| "{}".into());
        let lost = || {
            notify::action_error(
                "Couldn't open the dialog",
                "Surfboard's dialog helper (surfboard-dialog) is missing or could not start.",
            );
        };
        for _ in 0..2 {
            if !self.ensure() {
                lost(); // the spawn failure is already logged
                return;
            }
            let delivered = self
                .0
                .helper
                .borrow_mut()
                .as_mut()
                .and_then(|child| child.stdin.as_mut())
                .map(|stdin| writeln!(stdin, "{line}").and_then(|_| stdin.flush()).is_ok())
                .unwrap_or(false);
            if delivered {
                *self.0.open.borrow_mut() = Some(DialogFlow { token, kind });
                return;
            }
            if let Some(mut child) = self.0.helper.borrow_mut().take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        eprintln!("[dialog] helper is unreachable; dialog dropped");
        lost();
    }

    /// True when a live helper (existing or freshly spawned) holds the slot.
    /// Unlike the menu, the helper's reports never reach the frontend: they
    /// are validated and persisted here and answered on the same pipe.
    fn ensure(&self) -> bool {
        use std::process::Stdio;

        {
            let mut slot = self.0.helper.borrow_mut();
            if let Some(child) = slot.as_mut() {
                match child.try_wait() {
                    Ok(None) => return true,
                    Ok(Some(status)) => {
                        eprintln!("[dialog] helper exited with {status}; respawning");
                        *slot = None;
                    }
                    Err(error) => {
                        eprintln!("[dialog] helper state check failed: {error}; respawning");
                        if let Some(mut child) = slot.take() {
                            let _ = child.kill();
                            let _ = child.wait();
                        }
                    }
                }
            }
        }
        let Some(path) = dialog_bin_path() else {
            eprintln!("[dialog] could not locate surfboard-dialog binary");
            return false;
        };
        let mut child = match std::process::Command::new(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(error) => {
                eprintln!("[dialog] spawn {path:?} failed: {error}");
                return false;
            }
        };

        let spawn = self.0.spawns.get() + 1;
        self.0.spawns.set(spawn);
        let stdout = child.stdout.take();
        let (tx, rx) = async_channel::unbounded::<String>();
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            if let Some(stdout) = stdout {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    if tx.send_blocking(line).is_err() {
                        break;
                    }
                }
            }
        });
        {
            let host = self.clone();
            rt::spawn(async move {
                while let Ok(line) = rx.recv().await {
                    host.handle_report(&line);
                }
                // Helper gone (EOF: its idle exit, or a crash). A replaced
                // helper's late EOF is no news: `present` already killed and
                // reaped it, and the flow open now is its successor's.
                if host.0.spawns.get() != spawn {
                    return;
                }
                // Whatever dialog it showed died with it, and it is reaped
                // now rather than left a zombie until the next dialog. Off
                // the loop: its stdout closes just before it is gone.
                *host.0.open.borrow_mut() = None;
                if let Some(mut child) = host.0.helper.borrow_mut().take() {
                    std::thread::spawn(move || {
                        let _ = child.wait();
                    });
                }
            });
        }
        *self.0.helper.borrow_mut() = Some(child);
        true
    }

    /// One helper report. Reports whose token doesn't match the open flow are
    /// stale (superseded or already-closed dialog) and are dropped.
    fn handle_report(&self, line: &str) {
        let Ok(report) = serde_json::from_str::<serde_json::Value>(line) else {
            eprintln!("[dialog] unparseable helper report: {line}");
            return;
        };
        let token = report
            .get("token")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let action = report
            .get("action")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let kind = {
            let open = self.0.open.borrow();
            match open.as_ref() {
                Some(flow) if flow.token == token => Some(flow.kind.clone()),
                _ => None,
            }
        };
        let Some(kind) = kind else {
            hover_debug(&format!("stale dialog report action={action} token={token}"));
            return;
        };
        match action {
            "cancel" => {
                *self.0.open.borrow_mut() = None;
            }
            "submit" => {
                let values = report
                    .get("values")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null);
                let result = match &kind {
                    DialogKind::EditPin { pin_id } => self.submit_pin_edit(pin_id, &values),
                    DialogKind::ImportPreset { settings, pins } => {
                        self.submit_preset_import(settings, pins.as_ref(), &values)
                    }
                    DialogKind::DeletePreset { name } => self.submit_preset_delete(name),
                };
                match result {
                    Ok(()) => {
                        self.send_op(&serde_json::json!({ "op": "accept", "token": token }));
                        *self.0.open.borrow_mut() = None;
                    }
                    Err(message) => {
                        self.send_op(&serde_json::json!({
                            "op": "reject",
                            "token": token,
                            "message": message,
                        }));
                        // Validation failed: leave the flow open, same as the
                        // helper leaves its dialog open.
                    }
                }
            }
            other => eprintln!("[dialog] unknown action {other:?}"),
        }
    }

    fn submit_pin_edit(&self, pin_id: &str, values: &serde_json::Value) -> Result<(), String> {
        apply_dialog_submit(&self.0.pins, &self.0.resolver, pin_id, values)?;
        send_pin_state(
            &self.0.webview,
            &mut self.0.resolver.borrow_mut(),
            &self.0.pins.borrow(),
            &self.0.last_tasks.borrow(),
            &self.0.last_json,
            false,
        );
        Ok(())
    }

    /// Commit an imported preset under the name the user settled on. It only
    /// joins the list: `active_preset` and the live settings are untouched, so
    /// an import can never become the baseline the changed-value dots measure
    /// against until it is explicitly loaded.
    fn submit_preset_import(
        &self,
        settings: &config::DockSettings,
        imported_pins: Option<&pins::PreparedPinImport>,
        values: &serde_json::Value,
    ) -> Result<(), String> {
        let name = values.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let added = self.0.presets.borrow_mut().add(name, settings);
        match added {
            Ok(name) => {
                let pin_result = if let Some(imported) = imported_pins {
                    let mode = match values
                        .get("pins")
                        .and_then(serde_json::Value::as_str)
                    {
                        Some("replace")
                            if imported.source_count == 0 || !imported.pins.is_empty() =>
                        {
                            pins::PinImportMode::Replace
                        }
                        _ => pins::PinImportMode::Merge,
                    };
                    let mut next = self.0.pins.borrow().clone();
                    let result = pins::apply_imported_pins(&mut next, &imported.pins, mode);
                    if let Err(error) = pins::save_checked(&next) {
                        // The preset was added immediately above. Roll that
                        // harmless settings-only file back so retrying the card
                        // does not hit a false duplicate-name error.
                        let _ = self.0.presets.borrow_mut().remove(&name);
                        return Err(error);
                    }
                    *self.0.pins.borrow_mut() = next;
                    send_pin_state(
                        &self.0.webview,
                        &mut self.0.resolver.borrow_mut(),
                        &self.0.pins.borrow(),
                        &self.0.last_tasks.borrow(),
                        &self.0.last_json,
                        false,
                    );
                    Some((mode, result))
                } else {
                    None
                };
                self.push_settings_snapshot();
                // The card is already animating out; the list it joined says so
                // quietly, next to the button that started this.
                let notice = preset_import_notice(&name, imported_pins, pin_result);
                push_preset_notice(
                    &self.0.settings_slot,
                    "ok",
                    &notice,
                );
                Ok(())
            }
            Err(error) => Err(error.to_string()),
        }
    }

    /// Delete the preset the confirmation named. The row vanishing is most of
    /// the feedback; the notice exists for the one consequence that is not
    /// visible in the list — deleting the ACTIVE preset drops the baseline the
    /// changed-value dots measure against back to factory defaults.
    fn submit_preset_delete(&self, name: &str) -> Result<(), String> {
        let was_active = self.0.config.borrow().active_preset.as_deref() == Some(name);
        match self.0.presets.borrow_mut().remove(name) {
            Ok(true) => {}
            Ok(false) => return Err("That preset is already gone.".into()),
            Err(error) => return Err(error.to_string()),
        }
        if was_active {
            // The baseline follows the preset out: nothing left to measure
            // changed-value dots against but factory defaults.
            self.0.config.borrow_mut().active_preset = None;
            config::save(&self.0.config.borrow());
        }
        self.push_settings_snapshot();
        let text = if was_active {
            format!("Deleted \u{201c}{name}\u{201d} — the baseline is factory defaults again.")
        } else {
            format!("Deleted \u{201c}{name}\u{201d}.")
        };
        push_preset_notice(&self.0.settings_slot, "ok", &text);
        Ok(())
    }

    /// Push a fresh settings snapshot, if the Settings window is open — both
    /// preset flows change the list it is showing.
    fn push_settings_snapshot(&self) {
        preset_state_changed(
            &self.0.settings_slot,
            &self.0.settings_revision,
            &self.0.config.borrow(),
            &self.0.presets,
        );
    }

    /// Write one control op to the helper's stdin (accept/reject a pending
    /// submit). Mirrors `dismiss_native_menu`'s fire-and-forget write: if the
    /// pipe is already gone the helper died and there is nothing to tell.
    fn send_op(&self, op: &serde_json::Value) {
        use std::io::Write;
        let line = serde_json::to_string(op).unwrap_or_else(|_| "{}".into());
        if let Some(child) = self.0.helper.borrow_mut().as_mut() {
            if let Some(stdin) = child.stdin.as_mut() {
                let _ = writeln!(stdin, "{line}").and_then(|_| stdin.flush());
            }
        }
    }
}

/// The delete confirmation: no fields at all — the card is headline, body and
/// buttons — with `destructive` turning the primary pill red. The body states
/// the consequence the list cannot show, and it differs for the active preset:
/// deleting that one also drops the baseline the changed-value dots measure
/// against. Both fit the two lines the body slot reserves.
fn dialog_spec_for_preset_delete(token: &str, name: &str, active: bool) -> serde_json::Value {
    let body = if active {
        "This can\u{2019}t be undone. The baseline returns to factory defaults."
    } else {
        "This can\u{2019}t be undone. Your current settings don\u{2019}t change."
    };
    serde_json::json!({
        "token": token,
        "offsetX": 0.0,
        "bottom": 0.0,
        "title": format!("Delete \u{201c}{name}\u{201d}?"),
        "body": body,
        "focus": "",
        "okLabel": "Delete",
        "cancelLabel": "Cancel",
        "destructive": true,
        "fields": [],
    })
}

/// The import prompt: always a name field, plus Merge/Replace when the source
/// explicitly carries pins. `offsetX`/`bottom` are required by the shared
/// dialog protocol and ignored by the centred card.
fn dialog_spec_for_preset_import(
    token: &str,
    source: &str,
    prefilled: &str,
    imported_pins: Option<&pins::PreparedPinImport>,
) -> serde_json::Value {
    let title = if source.trim().is_empty() {
        "Import preset".to_string()
    } else {
        format!("Import \u{201c}{source}\u{201d}")
    };
    let mut fields = vec![serde_json::json!({
        "type": "text",
        "id": "name",
        "label": "Save as",
        "value": prefilled,
        "placeholder": source,
    })];
    if let Some(imported) = imported_pins {
        let available = imported.pins.len();
        let skipped = imported.unavailable + imported.invalid;
        let label = if imported.source_count == 0 {
            "Pins — empty list".to_string()
        } else if skipped == 0 {
            format!("Pins — {available} included")
        } else {
            format!("Pins — {available} available, {skipped} skipped")
        };
        fields.push(serde_json::json!({
            "type": "choice",
            "id": "pins",
            "label": label,
            "value": "merge",
            "options": [
                {
                    "value": "merge",
                    "label": "Merge with current pins",
                    "detail": "Keep current pins and append new ones",
                },
                {
                    "value": "replace",
                    "label": "Replace current pins",
                    "detail": if imported.source_count > 0 && imported.pins.is_empty() {
                        "No usable pins from this file"
                    } else {
                        "Make these pins the complete dock"
                    },
                    "disabled": imported.source_count > 0 && imported.pins.is_empty(),
                },
            ],
        }));
    }
    serde_json::json!({
        "token": token,
        "offsetX": 0.0,
        "bottom": 0.0,
        "title": title,
        "focus": "name",
        "okLabel": "Import",
        "cancelLabel": "Cancel",
        "fields": fields,
    })
}

fn preset_import_notice(
    name: &str,
    imported: Option<&pins::PreparedPinImport>,
    outcome: Option<(pins::PinImportMode, pins::PinImportResult)>,
) -> String {
    let Some((imported, (mode, result))) = imported.zip(outcome) else {
        return format!("Imported \u{201c}{name}\u{201d}");
    };
    let action = match mode {
        pins::PinImportMode::Merge if result.applied == 0 => "no new pins".to_string(),
        pins::PinImportMode::Merge => format!("merged {}", pin_count(result.applied)),
        pins::PinImportMode::Replace => {
            format!("replaced the dock with {}", pin_count(result.applied))
        }
    };
    let mut notes = Vec::new();
    if imported.unavailable > 0 {
        notes.push(format!("{} unavailable", imported.unavailable));
    }
    if imported.invalid > 0 {
        notes.push(format!("{} invalid", imported.invalid));
    }
    if result.duplicates > 0 {
        notes.push(format!("{} already present", result.duplicates));
    }
    let suffix = if notes.is_empty() {
        String::new()
    } else {
        format!(" (skipped: {})", notes.join(", "))
    };
    format!("Imported \u{201c}{name}\u{201d}; {action}{suffix}")
}

fn pin_count(count: usize) -> String {
    format!("{count} {}", if count == 1 { "pin" } else { "pins" })
}

/// Locate the edit-dialog companion (sibling in dev, libexec when packaged).
fn dialog_bin_path() -> Option<std::path::PathBuf> {
    paths::helper("surfboard-dialog")
}

/// The open thumbnail popup helper: unlike the one-shot menu, its stdin stays
/// open for replacement specs while its stdout streams NDJSON events.
struct ThumbChild {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
}
type ThumbSession = Rc<RefCell<Option<ThumbChild>>>;

/// Spawn the thumbnail popup helper for one hover session (docs/thumbnail-popup.md).
/// The spec goes out as the first stdin line; every NDJSON event on stdout is
/// validated and forwarded to window.__dock.thumbEvent while the session is
/// still current (generation check — the same staleness scheme as the menu).
fn show_thumbs(
    webview: &DockView,
    surface: Option<edge::EdgeTrigger>,
    spec: &serde_json::Value,
    session: &ThumbSession,
    thumb_gen: &Rc<Cell<u64>>,
) {
    use std::io::{BufRead, Write};
    use std::process::Stdio;

    // Supersede first: even a launch failure must retire the previous popup and
    // resolve the frontend's newly-created session.
    let gen = thumb_gen.get().wrapping_add(1);
    thumb_gen.set(gen);
    kill_thumbs_child(session);

    let Some(path) = paths::helper("surfboard-thumbnailer") else {
        eprintln!("[thumbs] could not locate surfboard-thumbnailer binary");
        push_thumb_event(
            webview,
            &serde_json::json!({
                "event": "unavailable",
                "reason": "could not locate surfboard-thumbnailer binary"
            }),
        );
        return;
    };
    if !path.is_file() {
        eprintln!("[thumbs] helper binary is missing at {path:?}");
        push_thumb_event(
            webview,
            &serde_json::json!({
                "event": "unavailable",
                "reason": "surfboard-thumbnailer binary is not installed"
            }),
        );
        return;
    }
    let mut helper_spec = spec.clone();
    if let (Some(surface), Some(object)) = (surface, helper_spec.as_object_mut()) {
        if let Some(monitor) = surface.monitor() {
            if let Some(connector) = monitor.connector {
                object.insert(
                    "screen".into(),
                    serde_json::Value::String(connector.to_string()),
                );
            }
        }
    }
    let Ok(spec_line) = serde_json::to_string(&helper_spec) else {
        push_thumb_event(webview, &serde_json::json!({"event": "exit"}));
        return;
    };

    let mut child = match std::process::Command::new(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[thumbs] spawn {path:?} failed: {e}");
            push_thumb_event(
                webview,
                &serde_json::json!({
                    "event": "unavailable",
                    "reason": format!("could not start thumbnail helper: {e}")
                }),
            );
            return;
        }
    };
    let Some(mut stdin) = child.stdin.take() else {
        let _ = child.kill();
        let _ = child.wait();
        push_thumb_event(webview, &serde_json::json!({"event": "exit"}));
        return;
    };
    if writeln!(stdin, "{spec_line}").is_err() {
        let _ = child.kill();
        let _ = child.wait();
        push_thumb_event(webview, &serde_json::json!({"event": "exit"}));
        return;
    }
    let Some(stdout) = child.stdout.take() else {
        // Drop stdin before wait so a helper blocked on its first line cannot
        // deadlock this main-loop path.
        drop(stdin);
        let _ = child.kill();
        let _ = child.wait();
        push_thumb_event(webview, &serde_json::json!({"event": "exit"}));
        return;
    };
    *session.borrow_mut() = Some(ThumbChild { child, stdin });

    let (tx, rx) = async_channel::unbounded::<String>();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if tx.send_blocking(line).is_err() {
                break;
            }
        }
        // channel drop = EOF signal to the forwarding future
    });

    let webview = webview.clone();
    let session = session.clone();
    let thumb_gen = thumb_gen.clone();
    rt::spawn(async move {
        while let Ok(line) = rx.recv().await {
            if thumb_gen.get() != gen {
                return; // superseded: a newer popup owns the webview events now
            }
            // validate before injecting into JS; skip anything malformed
            let Ok(event) = serde_json::from_str::<serde_json::Value>(&line) else {
                eprintln!("[thumbs] ignoring malformed event line {line:?}");
                continue;
            };
            push_thumb_event(&webview, &event);
        }
        // helper exited on its own (EOF, empty spec, or crash): reap it and let
        // the frontend clear its popup state if this session is still current
        if thumb_gen.get() != gen {
            return;
        }
        if let Some(mut s) = session.borrow_mut().take() {
            let _ = s.child.wait();
        }
        push_thumb_event(&webview, &serde_json::json!({"event": "exit"}));
    });
}

fn push_thumb_event(webview: &DockView, event: &serde_json::Value) {
    // The frontend turns window previews off for the session on this event.
    if event["event"] == "unavailable" {
        let reason = event["reason"]
            .as_str()
            .unwrap_or("the preview helper failed");
        notify::background_error(
            "Window previews are off",
            &format!("They stay off until the Dock restarts ({reason})."),
        );
    }
    let event_json = serde_json::to_string(event).unwrap_or_else(|_| "{}".into());
    webview.call("thumbEvent", &event_json);
}

fn tooltip_baseline_px(max_zoom: f64) -> i32 {
    if max_zoom > 1.0 {
        5
    } else {
        10
    }
}

fn tooltip_clearance_px(max_zoom: f64, user_offset: i32) -> i32 {
    tooltip_baseline_px(max_zoom) + user_offset
}

fn tooltip_floating_margin_px(floating_margin: f64) -> i32 {
    if floating_margin.is_finite() {
        floating_margin.round().max(0.0) as i32
    } else {
        0
    }
}

fn tooltip_zone(
    raw_zone: i32,
    reserves_space: bool,
    floating_margin: f64,
    max_zoom: f64,
    user_offset: i32,
) -> i32 {
    let margin = tooltip_floating_margin_px(floating_margin);
    let base = if reserves_space { raw_zone } else { -margin };
    base - tooltip_clearance_px(max_zoom, user_offset)
}

/// Convert the frontend's logical tooltip anchor to a margin from the true
/// screen edge. The GTK tooltip is exclusive-zone 0, so KWin first places it
/// above the plate strut and the helper cancels that displacement via `zone`.
/// The Qt thumbnail is exclusive-zone -1 and starts at the screen edge; folding
/// in the invariant floating-margin displacement plus the same clearance makes
/// both arrow tips land at the identical screen Y.
/// The startup rescue's reason for the user's toast (`StartupRescued`).
fn startup_rescue_reason(reason: &str) -> &'static str {
    match reason {
        "watchdog" => "the startup reveal never began",
        "stuck" => "its startup stopped making progress",
        "reveal-forced" => "the dock did not answer a reveal",
        "reveal-quiet" => "the dock's slide stopped",
        _ => "its startup stalled",
    }
}

fn tooltip_screen_bottom(
    frontend_bottom: f64,
    floating_margin: f64,
    max_zoom: f64,
    user_offset: i32,
) -> i32 {
    let anchor = if frontend_bottom.is_finite() {
        frontend_bottom.round().max(0.0) as i32
    } else {
        0
    };
    let margin = tooltip_floating_margin_px(floating_margin);
    (anchor + margin + tooltip_clearance_px(max_zoom, user_offset)).max(0)
}

/// The popup draws a tooltip-style pointer, so every open/replacement spec is
/// normalized to the tooltip's complete geometry contract: live arrow shape
/// and the same physical arrow-tip Y. The thumbnailer therefore needs no copy
/// of dock settings or knowledge of the plate's exclusive zone.
fn thumbs_spec_with_tooltip_geometry(
    spec: &serde_json::Value,
    config: &config::Config,
) -> serde_json::Value {
    let mut spec = spec.clone();
    if let Some(map) = spec.as_object_mut() {
        let frontend_bottom = map
            .get("bottom")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0);
        map.insert(
            "bottom".to_string(),
            serde_json::json!(tooltip_screen_bottom(
                frontend_bottom,
                config.layout.floating_margin,
                config.layout.max_zoom,
                config.behavior.tooltip_offset_px,
            )),
        );
        let tooltip = &config.surfaces.tooltip;
        map.insert(
            "arrow".to_string(),
            serde_json::json!({
                "height": tooltip.arrow_height,
                "half": tooltip.arrow_half,
                "shoulder": tooltip.shoulder,
                "tipRadius": tooltip.tip_radius,
            }),
        );
    }
    spec
}

/// A thumbnail popup's open or replacement spec: the tooltip geometry plus its
/// paint. (Pointed menus share only the geometry.)
fn thumbs_spec(spec: &serde_json::Value, config: &config::Config) -> serde_json::Value {
    let mut spec = thumbs_spec_with_tooltip_geometry(spec, config);
    if let Some(map) = spec.as_object_mut() {
        map.insert("surface".to_string(), popup_surface(config));
    }
    spec
}

/// The popup's paint, resolved for its painter (thumbnailer/popup.qml, the
/// Grid panel's TooltipSurface rules): its own glass or the plate's, its own
/// corner radius, and the tooltip's inset, whose arrow it already wears.
fn popup_surface(config: &config::Config) -> serde_json::Value {
    let previews = &config.window_previews;
    let mut surface = serde_json::to_value(previews.popup_glass(&config.surfaces.plate))
        .unwrap_or_else(|_| serde_json::json!({}));
    if let Some(map) = surface.as_object_mut() {
        map.insert("radius".into(), serde_json::json!(previews.corner_radius));
        map.insert("inset".into(), serde_json::json!(config.surfaces.tooltip.inset));
        map.remove("blur_radius");
    }
    surface
}

fn popup_paint(config: &config::Config) -> plate_blur::PopupPaint {
    let glass = config.window_previews.popup_glass(&config.surfaces.plate);
    plate_blur::PopupPaint {
        fill: glass.background_opacity,
        radius: config.window_previews.corner_radius,
        exponent: glass.squircle_exponent(),
        inset: config.surfaces.tooltip.inset,
    }
}

/// The thumbnail popup's appearance: its own Window previews settings, or the
/// dock plate's glass it matches. Every change restyles an open popup in
/// place and republishes its blur shape; a new popup reads the spec.
struct PopupStyle {
    session: ThumbSession,
    blur: plate_blur::PlateBlur,
    /// The paint last applied, so a change to anything else (a tooltip or
    /// badge slider) neither restyles nor republishes the popup.
    last: RefCell<serde_json::Value>,
}

impl PopupStyle {
    fn new(session: ThumbSession, blur: plate_blur::PlateBlur, config: &config::Config) -> Self {
        blur.popup(popup_paint(config));
        Self { session, blur, last: RefCell::new(popup_surface(config)) }
    }

    fn changed(&self, config: &config::Config) {
        let surface = popup_surface(config);
        if *self.last.borrow() == surface {
            return;
        }
        update_thumbs(&self.session, &serde_json::json!({"op": "style", "surface": &surface}));
        self.blur.popup(popup_paint(config));
        *self.last.borrow_mut() = surface;
    }
}

/// The default file manager as the dock names that app, for the Fan's
/// overflow pill and a folder menu's Open in File Manager.
fn file_manager_name(resolver: &RefCell<apps::Resolver>) -> Option<String> {
    launcher::file_manager_id()
        .map(|id| resolver.borrow_mut().meta(&id).0)
        .filter(|name| !name.is_empty())
}

/// The host owns the runtime switch. Native menus keep their original anchor;
/// pointed root menus share the tooltip's shape and screen-edge placement.
/// Either way the dock's menus learn where the tooltip band ends (`tooltipTop`),
/// so the helper reports only the menu surfaces that reach into it.
fn menu_spec_with_tooltip_geometry(
    spec: &serde_json::Value,
    config: &config::Config,
) -> serde_json::Value {
    let kind = spec.get("kind").and_then(serde_json::Value::as_str);
    if !matches!(kind, Some("icon" | "dock")) {
        return spec.clone();
    }
    let Some(bottom) = spec
        .get("tooltipBottom")
        .and_then(serde_json::Value::as_f64)
        .filter(|bottom| bottom.is_finite())
    else {
        return spec.clone();
    };
    let mut spec = spec.clone();
    if let Some(height) = spec
        .get("tooltipHeight")
        .and_then(serde_json::Value::as_f64)
        .filter(|height| height.is_finite() && *height > 0.0)
    {
        spec["tooltipTop"] = serde_json::json!(tooltip_band_top(bottom, height, config));
    }
    if !config.menus.arrows {
        return spec;
    }
    spec["bottom"] = serde_json::json!(bottom);
    thumbs_spec_with_tooltip_geometry(&spec, config)
}

/// Top edge of the tooltip band as a margin from the true screen edge: the
/// arrow tip, then the arrow and the label body the frontend measured, as
/// surfboard-tooltip sizes its surface.
fn tooltip_band_top(frontend_bottom: f64, body_height: f64, config: &config::Config) -> i32 {
    let tip = tooltip_screen_bottom(
        frontend_bottom,
        config.layout.floating_margin,
        config.layout.max_zoom,
        config.behavior.tooltip_offset_px,
    );
    let arrow = config.surfaces.tooltip.arrow_height;
    let arrow = if arrow.is_finite() {
        arrow.clamp(0.0, 32.0).ceil() as i32
    } else {
        0
    };
    tip + arrow + body_height.ceil() as i32
}

/// A helper line carrying the spans an open menu covers in the tooltip band,
/// as the script handing them to the dock; `None` for result lines.
fn menu_zone_args(report: &serde_json::Value) -> Option<String> {
    let zone = report.get("zone")?;
    let token = report
        .get("token")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let zone_json = serde_json::to_string(zone).ok()?;
    let token_json = serde_json::to_string(token).ok()?;
    Some(format!("{zone_json}, {token_json}"))
}

#[cfg(test)]
fn menu_zone_script(report: &serde_json::Value) -> Option<String> {
    let args = menu_zone_args(report)?;
    Some(format!(
        "window.__dock && window.__dock.menuZone && window.__dock.menuZone({args});"
    ))
}

#[cfg(test)]
mod tooltip_anchor_tests {
    use super::{
        menu_lost_with_helper, menu_spec_with_tooltip_geometry, menu_zone_script,
        thumbs_spec_with_tooltip_geometry, tooltip_screen_bottom, tooltip_zone,
    };

    #[test]
    fn menu_arrow_runtime_switch_and_scope_preserve_ordinary_menus() {
        let mut config = crate::config::Config::default();
        for enabled in [false, true, false] {
            config.menus.arrows = enabled;
            for kind in ["icon", "dock", "settings", "submenu", ""] {
                let spec = serde_json::json!({
                    "kind": kind, "bottom": 140, "tooltipBottom": 120,
                    "offsetX": -80, "arrowOffsetX": -90, "token": "current", "items": [],
                });
                let result = menu_spec_with_tooltip_geometry(&spec, &config);
                if enabled && matches!(kind, "icon" | "dock") {
                    let mut popup = spec.clone();
                    popup["bottom"] = serde_json::json!(120);
                    assert_eq!(result, thumbs_spec_with_tooltip_geometry(&popup, &config));
                } else {
                    assert_eq!(result, spec);
                }
            }
        }
        config.menus.arrows = true;
        let legacy = serde_json::json!({"kind": "icon", "bottom": 140, "items": []});
        assert_eq!(menu_spec_with_tooltip_geometry(&legacy, &config), legacy);
    }

    #[test]
    fn dock_menus_learn_the_tooltip_band_top_in_both_frame_modes() {
        let mut config = crate::config::Config::default();
        config.layout.floating_margin = 8.0;
        config.layout.max_zoom = 1.8;
        config.behavior.tooltip_offset_px = 0;
        config.surfaces.tooltip.arrow_height = 7.5;
        for arrows in [false, true] {
            config.menus.arrows = arrows;
            for kind in ["icon", "dock"] {
                let spec = serde_json::json!({
                    "kind": kind, "bottom": 140, "tooltipBottom": 120, "tooltipHeight": 31.5,
                    "offsetX": 0, "token": "current", "items": [],
                });
                let result = menu_spec_with_tooltip_geometry(&spec, &config);
                // Tip at 133 (see below), an 8px arrow, a 32px label body.
                assert_eq!(result["tooltipTop"], 173, "arrows {arrows}, {kind}");
                assert_eq!(result["bottom"], if arrows { 133 } else { 140 });
            }
        }
        for height in [serde_json::json!(0), serde_json::json!(-4), serde_json::json!("tall")] {
            let spec = serde_json::json!({
                "kind": "icon", "tooltipBottom": 120, "tooltipHeight": height, "items": [],
            });
            assert!(menu_spec_with_tooltip_geometry(&spec, &config)
                .get("tooltipTop")
                .is_none());
        }
        let settings = serde_json::json!({
            "kind": "settings", "tooltipBottom": 120, "tooltipHeight": 30, "items": [],
        });
        assert_eq!(menu_spec_with_tooltip_geometry(&settings, &config), settings);
    }

    #[test]
    fn menu_zone_lines_reach_the_dock_and_results_do_not() {
        let zone = serde_json::json!({"token": "s:4", "zone": [[-130, 130], [118.5, 213]]});
        assert_eq!(
            menu_zone_script(&zone).as_deref(),
            Some(
                r#"window.__dock && window.__dock.menuZone && window.__dock.menuZone([[-130,130],[118.5,213]], "s:4");"#
            )
        );
        assert!(menu_zone_script(&serde_json::json!({"token": "s:4", "id": ""})).is_none());
        assert!(menu_zone_script(&serde_json::json!({"token": "s:4", "id": "pin"})).is_none());
    }

    #[test]
    fn only_the_current_helper_takes_its_menu_with_it() {
        let mut open = Some("s:4".to_string());
        assert_eq!(
            menu_lost_with_helper(3, 2, &mut open),
            None,
            "a replaced helper"
        );
        assert_eq!(open.as_deref(), Some("s:4"), "the next menu stays open");
        assert_eq!(
            menu_lost_with_helper(3, 3, &mut open).as_deref(),
            Some("s:4")
        );
        assert_eq!(open, None);
        assert_eq!(
            menu_lost_with_helper(3, 3, &mut open),
            None,
            "no menu was open"
        );
    }

    #[test]
    fn direct_popup_margin_matches_the_zoomed_tooltip_tip() {
        // Shipped geometry: frontend anchor 120, invariant margin 8, zoomed
        // baseline 5. This is the tooltip's actual screen-edge tip at 133px.
        assert_eq!(tooltip_screen_bottom(120.0, 8.0, 1.8, 0), 133);
    }

    #[test]
    fn direct_popup_margin_tracks_flat_baseline_and_user_offset() {
        assert_eq!(tooltip_screen_bottom(76.0, 12.0, 1.0, -3), 95);
        assert_eq!(tooltip_screen_bottom(76.0, 12.0, 1.0, 24), 122);
    }

    #[test]
    fn direct_margin_matches_zone_zero_placement_in_every_dock_regime() {
        // Floating and docked styles have different logical anchors/raw zones,
        // while reserving and auto-hide modes choose different layer origins.
        // All four routes must reduce to the same direct screen-edge margin.
        for (raw_zone, frontend_bottom) in [(82, 120.0), (74, 112.0)] {
            for reserves_space in [true, false] {
                let margin = 8;
                let zone = tooltip_zone(raw_zone, reserves_space, 8.0, 1.8, 0);
                let layer_origin = if reserves_space {
                    raw_zone + margin
                } else {
                    0
                };
                assert_eq!(
                    layer_origin + frontend_bottom as i32 - zone,
                    tooltip_screen_bottom(frontend_bottom, 8.0, 1.8, 0)
                );
            }
        }
    }

    #[test]
    fn thumbnail_spec_receives_the_complete_tooltip_geometry() {
        let mut config = crate::config::Config::default();
        config.layout.floating_margin = 8.0;
        config.layout.max_zoom = 1.8;
        config.behavior.tooltip_offset_px = 2;
        config.surfaces.tooltip.arrow_height = 9.0;

        let spec = thumbs_spec_with_tooltip_geometry(
            &serde_json::json!({"bottom": 120, "windows": [{"uuid": "a"}]}),
            &config,
        );
        assert_eq!(spec["bottom"], 135);
        assert_eq!(spec["arrow"]["height"], 9.0);
        assert_eq!(
            spec["arrow"]["tipRadius"],
            config.surfaces.tooltip.tip_radius
        );
        // Pointed menus share the geometry but not the popup's paint.
        assert!(spec.get("surface").is_none());
    }

    #[test]
    fn thumbnail_spec_carries_the_popup_paint_with_its_own_radius() {
        let mut config = crate::config::Config::default();
        config.surfaces.plate.radius = 32.0;
        config.surfaces.plate.outline_style = "glass".into();
        config.surfaces.plate.background_opacity = 0.3;
        config.surfaces.tooltip.inset = 1.5;
        config.window_previews.corner_radius = 12.0;

        let spec = super::thumbs_spec(&serde_json::json!({"bottom": 120, "windows": []}), &config);
        let surface = &spec["surface"];
        assert_eq!(surface["outline_style"], "glass");
        assert_eq!(surface["background_opacity"], 0.3);
        assert_eq!(surface["k"], config.surfaces.plate.k);
        assert_eq!(surface["radius"], 12.0);
        assert_eq!(surface["inset"], 1.5);
        assert!(surface.get("blur_radius").is_none());
        assert_eq!(spec["arrow"]["height"], config.surfaces.tooltip.arrow_height);

        // An own glass replaces the plate's paint, never the radius.
        let mut own = config.surfaces.plate.clone();
        own.background_opacity = 0.55;
        own.outline_style = "dual".into();
        config.window_previews.glass = Some(own);
        let surface = super::popup_surface(&config);
        assert_eq!(surface["background_opacity"], 0.55);
        assert_eq!(surface["outline_style"], "dual");
        assert_eq!(surface["radius"], 12.0);

        let paint = super::popup_paint(&config);
        assert_eq!(paint.fill, 0.55);
        assert_eq!(paint.radius, 12.0);
        assert_eq!(paint.inset, 1.5);
        assert_eq!(paint.exponent, config.surfaces.plate.squircle_exponent());
    }
}

/// Send a replacement spec line to the open popup, if any.
fn update_thumbs(session: &ThumbSession, spec: &serde_json::Value) {
    use std::io::Write;
    let spec_line = serde_json::to_string(spec).unwrap_or_else(|_| "{}".into());
    if let Some(s) = session.borrow_mut().as_mut() {
        if writeln!(s.stdin, "{spec_line}").is_err() {
            eprintln!("[thumbs] update write failed (helper gone?)");
        }
    }
}

/// Move only the pointed arrow inside the existing thumbnail surface. Zoom
/// animation sends this compact update instead of re-sending window rows and
/// needlessly reconciling screencast streams every frame.
fn update_thumb_anchor(session: &ThumbSession, offset_x: f64) {
    if !offset_x.is_finite() {
        return;
    }
    update_thumbs(
        session,
        &serde_json::json!({"op": "anchor", "arrowOffsetX": offset_x}),
    );
}

/// Dismiss the open thumbnail popup, if any, and invalidate any events still
/// in flight from it.
fn dismiss_thumbs(session: &ThumbSession, thumb_gen: &Rc<Cell<u64>>) {
    thumb_gen.set(thumb_gen.get().wrapping_add(1));
    kill_thumbs_child(session);
}

fn kill_thumbs_child(session: &ThumbSession) {
    if let Some(s) = session.borrow_mut().take() {
        let ThumbChild { child, stdin } = s;
        // Closing stdin sends EOF, which the helper handles by unmapping its layer
        // surface cleanly before it exits (compositor drops the blur in the same
        // frame) — see gracefulQuit in thumbnailer/main.cpp.
        drop(stdin);
        // Reap on a detached thread, NOT on the dock's main loop. Blocking here to
        // wait for the exit means a short (150ms) guillotine: if the helper's own
        // event loop is busy rendering streams, its EOF handler can run *after*
        // that window, so the fallback SIGKILL fires before the graceful unmap and
        // leaves a frozen ghost on screen. Off-thread, the main loop returns at
        // once and the helper always gets to unmap at its own pace; the SIGKILL is
        // a true last resort (2s) only if it genuinely wedges.
        std::thread::spawn(move || {
            let mut child = child;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => return, // exited cleanly, already reaped
                    Ok(None) if std::time::Instant::now() < deadline => {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    _ => break,
                }
            }
            let _ = child.kill();
            let _ = child.wait(); // reap it (dropping a Child would leave a zombie)
        });
    }
}

type SurfaceChild = Rc<RefCell<Option<std::process::Child>>>;

#[derive(Clone)]
struct DockVisibilityManager(Rc<DockVisibilityInner>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RevealPhase {
    Idle,
    Preparing(u64),
    Starting { generation: u64, finished: bool },
    Sliding(u64),
    /// A streamed hide slide is walking both surfaces down; `hidden` is
    /// already true. The generation gates its stream and completion ack.
    Retracting(u64),
}

impl RevealPhase {
    fn icon_input_unlocked(self) -> bool {
        matches!(self, Self::Idle)
    }
}

fn edge_hole_ready(input_active: bool, handoff_pending: bool, handoff_hole_open: bool) -> bool {
    input_active && (!handoff_pending || handoff_hole_open)
}

fn edge_geometry_locked(edge_revealed: bool, input_active: bool, handoff_pending: bool) -> bool {
    edge_revealed && (!input_active || handoff_pending)
}

const EDGE_REVEAL_CAPTURE_PX: i32 = 24;
const EDGE_REVEAL_SETTLE_MS: u64 = 250;
// How long a drag that left the edge strip or the dock surface holds the dock
// for the other surface's enter (`await_drag_handoff`). The dock surface's
// arrives through the QML bridge, after the strip's leave.
const DRAG_HANDOFF_MS: u64 = 150;

/// A wider strip only after pointer contact with the configured edge. This changes
/// spatial tolerance, not pointer ownership or the configured hide delay.
#[derive(Clone, Copy, Debug, Default)]
struct EdgeRevealCapture {
    until: Option<std::time::Instant>,
}

impl EdgeRevealCapture {
    fn start(now: std::time::Instant, reveal_delay_ms: u32, animation_ms: u32) -> Self {
        // Covers dwell, the 1500ms frontend-readiness fallback, and the slide
        // deadline. Normal completion shortens this to the settling interval.
        let budget_ms = u64::from(reveal_delay_ms) + u64::from(animation_ms) + 2_000;
        Self {
            until: Some(now + std::time::Duration::from_millis(budget_ms)),
        }
    }

    fn settled(self, now: std::time::Instant) -> Self {
        Self {
            until: self.until.map(|until| {
                until.min(now + std::time::Duration::from_millis(EDGE_REVEAL_SETTLE_MS))
            }),
        }
    }

    fn active(self, now: std::time::Instant) -> bool {
        self.until.is_some_and(|until| now < until)
    }
}

fn edge_input_band(
    width: i32,
    surface_height: i32,
    configured_height: i32,
    expanded: bool,
) -> edge::Rect {
    let height = if expanded {
        configured_height.max(EDGE_REVEAL_CAPTURE_PX)
    } else {
        configured_height
    }
    .clamp(1, surface_height.max(1));
    edge::Rect::new(0, surface_height.max(1) - height, width.max(1), height)
}

/// Which surface currently owns an edge-triggered pointer. Cutting the
/// Overlay strip's hole can produce its leave before KWin replays the enter on
/// the already-committed icon input region. Preserve that committed ownership
/// across the gap: a stationary pointer has no later motion with which to
/// repair a dropped enter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct EdgePointerOwnership {
    strip_inside: bool,
    committed_icon_generation: Option<u64>,
}

impl EdgePointerOwnership {
    fn strip_entered(self) -> Self {
        Self {
            strip_inside: true,
            committed_icon_generation: None,
        }
    }

    fn strip_left(mut self) -> Self {
        self.strip_inside = false;
        self
    }

    fn icon_region_committed(mut self, generation: u64) -> Self {
        if self.strip_inside {
            self.committed_icon_generation = Some(generation);
        }
        self
    }

    fn without_committed_icon(mut self) -> Self {
        self.committed_icon_generation = None;
        self
    }

    fn owns_reveal(self) -> bool {
        self.strip_inside || self.committed_icon_generation.is_some()
    }
}

fn edge_hover_seed_abandoned(
    pointer_inside: bool,
    ownership: EdgePointerOwnership,
    hover_outside: bool,
) -> bool {
    !pointer_inside && !ownership.owns_reveal() && !hover_outside
}

#[cfg(test)]
mod preset_view_tests {
    use super::*;

    #[test]
    fn pin_bearing_imports_offer_merge_first_and_replace_explicitly() {
        let prepared = pins::PreparedPinImport {
            pins: vec![pins::app_pin("org.example.App")],
            source_count: 3,
            unavailable: 1,
            invalid: 1,
        };
        let spec = dialog_spec_for_preset_import("token", "Shared", "Shared", Some(&prepared));
        let fields = spec["fields"].as_array().unwrap();
        let choice = fields.iter().find(|field| field["type"] == "choice").unwrap();

        assert_eq!(choice["value"], "merge");
        assert_eq!(choice["options"][0]["value"], "merge");
        assert_eq!(choice["options"][1]["value"], "replace");
        assert_eq!(choice["options"][1]["disabled"], false);
        assert_eq!(choice["label"], "Pins — 1 available, 2 skipped");

        let unusable = pins::PreparedPinImport {
            pins: Vec::new(),
            source_count: 2,
            unavailable: 2,
            invalid: 0,
        };
        let unusable_spec =
            dialog_spec_for_preset_import("token", "Missing", "Missing", Some(&unusable));
        assert_eq!(unusable_spec["fields"][1]["options"][1]["disabled"], true);

        let explicitly_empty = pins::PreparedPinImport {
            pins: Vec::new(),
            source_count: 0,
            unavailable: 0,
            invalid: 0,
        };
        let empty_spec =
            dialog_spec_for_preset_import("token", "Empty", "Empty", Some(&explicitly_empty));
        assert_eq!(empty_spec["fields"][1]["options"][1]["disabled"], false);

        let settings_only = dialog_spec_for_preset_import("token", "Plain", "Plain", None);
        assert!(settings_only["fields"]
            .as_array()
            .unwrap()
            .iter()
            .all(|field| field["type"] != "choice"));
    }

    #[test]
    fn import_notice_reports_pin_outcome_and_skips() {
        let prepared = pins::PreparedPinImport {
            pins: vec![pins::app_pin("org.example.App")],
            source_count: 3,
            unavailable: 1,
            invalid: 1,
        };
        assert_eq!(
            preset_import_notice(
                "Shared",
                Some(&prepared),
                Some((
                    pins::PinImportMode::Merge,
                    pins::PinImportResult {
                        applied: 1,
                        duplicates: 2,
                    },
                )),
            ),
            "Imported “Shared”; merged 1 pin (skipped: 1 unavailable, 1 invalid, 2 already present)"
        );
    }

    #[test]
    fn saving_releases_the_store_before_the_view_refreshes() {
        use std::sync::atomic::{AtomicU32, Ordering};

        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "surfboard-save-refresh-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Rc::new(RefCell::new(presets::Store::with_dir(dir)));
        let settings = config::DockSettings::default();

        let saved = save_preset(&store, "Night", &settings).unwrap();
        let config = config::Config {
            active_preset: Some(saved),
            ..Default::default()
        };
        let view = PresetView::build(&config, &mut store.borrow_mut());

        assert_eq!(view.rows.len(), 1);
        assert_eq!(view.rows[0]["name"], "Night");
        assert_eq!(view.baseline_for.as_deref(), Some("Night"));
    }

    /// The bug this predicate exists for: delete the active preset (baseline
    /// becomes factory defaults), then load another one. The names list is
    /// refreshed by the delete, but nothing tells the cache that the BASELINE
    /// moved — so every changed-value dot stayed lit against defaults, the
    /// baseline row claimed "Current settings contain changes", and the loaded
    /// row read "Active · modified", until the window was reopened.
    #[test]
    fn a_baseline_read_for_another_preset_is_stale() {
        let mut config = config::Config {
            active_preset: Some("Night".into()),
            ..Default::default()
        };
        let view = PresetView {
            baseline_for: config.active_preset.clone(),
            ..Default::default()
        };
        assert!(!view.baseline_is_stale(&config));

        // deleting the active preset drops the baseline to defaults...
        config.active_preset = None;
        assert!(view.baseline_is_stale(&config));

        // ...and loading any preset moves it again
        config.active_preset = Some("Day".into());
        assert!(view.baseline_is_stale(&config));

        // a live-settings edit does not: same preset, same baseline
        let view = PresetView {
            baseline_for: Some("Day".into()),
            ..Default::default()
        };
        config.layout.icon_size = 72.0;
        assert!(!view.baseline_is_stale(&config));
    }
}

#[cfg(test)]
mod reveal_state_tests {
    use super::{
        edge_geometry_locked, edge_hole_ready, edge_hover_seed_abandoned, edge_input_band,
        EdgePointerOwnership, EdgeRevealCapture, RevealPhase,
    };

    #[test]
    fn one_pixel_activation_tolerates_jitter_only_during_capture() {
        let region = |rect| {
            let mut region = crate::edge::Region::default();
            region.union_rectangle(rect);
            region
        };
        let normal = region(edge_input_band(400, 24, 1, false));
        let mut capture = region(edge_input_band(400, 24, 1, true));
        assert!(normal.contains(200, 23));
        assert!(!normal.contains(200, 22));
        assert!(capture.contains(200, 22));
        assert!(capture.contains(200, 0));
        assert!(!capture.contains(200, -1));
        assert!(!capture.contains(400, 23));

        // Icon handoff still cuts through the expanded strip; its sides can
        // retain the pointer briefly without intercepting clicks on icons.
        capture.subtract_rectangle(crate::edge::Rect::new(100, 0, 200, 24));
        assert!(!capture.contains(200, 22));
        assert!(capture.contains(50, 22));
    }

    #[test]
    fn capture_preserves_larger_sensitivity_and_clips_to_actual_surface() {
        for configured in [24, 32, 64] {
            let normal = edge_input_band(400, configured, configured, false);
            let capture = edge_input_band(400, configured, configured, true);
            assert_eq!(normal, capture);
            assert_eq!(capture.height, configured);
            assert_eq!(capture.y, 0);
        }
        let configuring = edge_input_band(400, 1, 1, true);
        assert_eq!(configuring.y, 0);
        assert_eq!(configuring.height, 1);
    }

    #[test]
    fn capture_outlasts_dwell_and_slide_then_expires_without_renewal() {
        use std::time::{Duration, Instant};

        let now = Instant::now();
        let capture = EdgeRevealCapture::start(now, 2_000, 1_000);
        let finished = now + Duration::from_millis(3_100);
        assert!(capture.active(finished));
        let settled = capture.settled(finished);
        assert!(settled.active(finished + Duration::from_millis(249)));
        assert!(!settled.active(finished + Duration::from_millis(250)));
        assert!(!settled
            .settled(finished + Duration::from_millis(500))
            .active(finished + Duration::from_millis(500)));

        // A stalled reveal is bounded, and completion after a leave/reset
        // cannot re-arm capture for a pointer that has already gone.
        assert!(!capture.active(now + Duration::from_millis(5_000)));
        assert!(!EdgeRevealCapture::default().settled(finished).active(finished));
        let instant = EdgeRevealCapture::start(now, 0, 0).settled(now);
        assert!(instant.active(now + Duration::from_millis(249)));
        assert!(!instant.active(now + Duration::from_millis(250)));
    }

    #[test]
    fn icon_input_stays_locked_until_the_slide_finishes() {
        assert!(RevealPhase::Idle.icon_input_unlocked());
        assert!(!RevealPhase::Preparing(1).icon_input_unlocked());
        assert!(!RevealPhase::Starting {
            generation: 1,
            finished: false,
        }
        .icon_input_unlocked());
        assert!(!RevealPhase::Starting {
            generation: 1,
            finished: true,
        }
        .icon_input_unlocked());
        assert!(!RevealPhase::Sliding(1).icon_input_unlocked());
        assert!(!RevealPhase::Retracting(1).icon_input_unlocked());
    }

    #[test]
    fn edge_release_waits_for_both_reveal_and_surface_handoff() {
        assert!(edge_geometry_locked(true, false, false));
        assert!(edge_geometry_locked(true, true, true));
        assert!(!edge_geometry_locked(true, true, false));
        assert!(!edge_geometry_locked(false, false, true));

        assert!(!edge_hole_ready(false, false, false));
        assert!(!edge_hole_ready(true, true, false));
        assert!(edge_hole_ready(true, true, true));
        assert!(edge_hole_ready(true, false, false));
    }

    #[test]
    fn abandoned_edge_seed_requires_both_surfaces_to_be_empty() {
        let empty = EdgePointerOwnership::default();
        let strip = empty.strip_entered();
        assert!(edge_hover_seed_abandoned(false, empty, false));
        assert!(!edge_hover_seed_abandoned(true, empty, false));
        assert!(!edge_hover_seed_abandoned(false, strip, false));
        assert!(!edge_hover_seed_abandoned(false, empty, true));
    }

    #[test]
    fn stationary_pointer_survives_strip_to_committed_icon_handoff() {
        let strip = EdgePointerOwnership::default().strip_entered();
        let committed = strip.icon_region_committed(7);

        // Punching the strip hole generates this leave. If KWin drops the
        // corresponding icon enter, the committed icon region still owns the
        // same unmoved coordinate after the bounded handoff lease expires.
        let after_strip_leave = committed.strip_left();
        assert_eq!(after_strip_leave.committed_icon_generation, Some(7));
        assert!(after_strip_leave.owns_reveal());
        assert!(!edge_hover_seed_abandoned(
            false,
            after_strip_leave,
            false
        ));

        // A real icon crossing (or a later motion outside) is what releases
        // the provisional ownership, not a timer.
        let released = after_strip_leave.without_committed_icon();
        assert!(!released.owns_reveal());
        assert!(edge_hover_seed_abandoned(false, released, false));
    }
}

struct DockVisibilityInner {
    config: Rc<RefCell<config::Config>>,
    webview: DockView,
    // The edge-reveal strip (src/edge.rs).
    edge: edge::EdgeTrigger,
    plate: SurfaceChild,
    tooltip: SurfaceChild,
    tasks: Rc<RefCell<Vec<wl::Task>>>,
    current_desktops: RefCell<HashSet<String>>,
    /// KWin's show-desktop mode. Windows keep their geometry while it is on, so
    /// dodge has to be told rather than left to infer it (see wl::Snapshot).
    showing_desktop: Cell<bool>,
    plate_size: Cell<(i32, i32)>,
    icon_size: Rc<Cell<(i32, i32)>>,
    last_input: Rc<Cell<(i32, i32)>>,
    menu_open: Rc<RefCell<Option<String>>>,
    thumb_session: ThumbSession,
    stack_open: Rc<Cell<bool>>,
    // Frontend-owned internal pointer reorder. Unlike external DnD there are no
    // wl_data_device enter/leave events, so the bridge explicitly owns this
    // visibility lease until the follower's landing/fall spring completes.
    reorder_drag_active: Cell<bool>,
    dialog_open: Rc<RefCell<Option<DialogFlow>>>,
    settings_session: SettingsSlot,
    hidden: Cell<bool>,
    pointer_inside: Cell<bool>,
    // What the FRONTEND has been told about the pointer, which is not the same
    // question as `pointer_inside`: that one tracks the compositor's crossings
    // (and so auto-hide), this one tracks the dock silhouette the magnification
    // lives in. They diverge whenever a grab keeps pointer focus here after the
    // pointer has physically left — see `pointer_motion`.
    hover_outside: Cell<bool>,
    obstructed: Cell<bool>,
    // Dock is up because the user dwelled at the screen edge, but the pointer
    // has not reached the icons yet. Keeps the strip live (so lingering at
    // the edge holds the dock open) and floors the re-hide grace so a zero
    // hide delay cannot drop the dock mid-travel.
    edge_revealed: Cell<bool>,
    // The surface is tall enough at rest, but input stays at the user's
    // sensitivity until a pointer dwell arms this bounded expansion.
    edge_capture: Cell<EdgeRevealCapture>,
    // Actual trigger-strip presence plus provisional ownership by a committed
    // icon input region. The latter bridges a compositor-dropped enter for a
    // stationary pointer after the strip cuts its hole.
    edge_pointer_ownership: Cell<EdgePointerOwnership>,
    // Last pointer position reported by the edge surface. On reveal it is
    // translated into icon-window coordinates so magnification does not rely
    // on a later surface pointer move from a stationary pointer.
    edge_pointer: Cell<Option<(f64, f64)>>,
    // The edge surface is an Overlay layer while the icon surface is Top. A
    // reveal must commit the icon input region before punching the click-
    // through hole in the overlay, or KWin can focus the background between
    // those two commits. Keep a short handoff lease until the icon crossing
    // arrives; the generation invalidates late frame-clock callbacks.
    edge_handoff_pending: Cell<bool>,
    // False while the icon input-region commit is still being presented;
    // true once after-paint has authorized the trigger strip to cut its hole.
    // Keeps unrelated resize callbacks from releasing the strip early.
    edge_handoff_hole_open: Cell<bool>,
    // The after-paint handoff seeds the latest strip coordinate before the
    // compositor delivers the icon-surface enter. Suppress that enter's
    // duplicate seed so a stationary pointer cannot shift coordinate systems
    // for one frame at the end of the reveal.
    edge_handoff_pointer_seeded: Cell<bool>,
    // When the last seedPointer eval was sent, whatever its origin. The strip
    // relay throttles on it, and the enter-seed suppression trusts a prior
    // seed only while it is fresh enough to still match the pointer.
    last_pointer_seed: Cell<Option<std::time::Instant>>,
    // Whether the QML surface last reported the pointer inside (surface_pointer).
    surface_pointer_inside: Cell<bool>,
    // Retain a synthetic handoff position even if GTK drops the icon enter;
    // a covering window must still be able to retire that hover seed.
    last_icon_pointer: Cell<Option<(f64, f64)>>,
    input_occlusions: RefCell<Vec<visibility::Rect>>,
    edge_handoff_generation: Cell<u64>,
    // A drag-and-drop is hovering the strip / the dock surface. Tracked apart
    // from the pointer flags because the compositor routes a DnD session
    // through wl_data_device: no pointer crossings or motion arrive while a
    // drag is live, so the hover machinery above is blind to it. Two flags,
    // not one — the strip and the dock are separate surfaces, and GTK does
    // not order one's drag-leave against the other's drag-enter.
    drag_in_strip: Cell<bool>,
    drag_in_dock: Cell<bool>,
    // Live while a drag that left one of those surfaces may still be on its
    // way to the other (`await_drag_handoff`); holds the dock like the flags.
    drag_handoff_timer: RefCell<Option<rt::TimerId>>,
    // False until the first window snapshot delivers real geometry. Dodge
    // treats the unsettled state as obstructed so a cold start under a
    // maximized window never flashes the dock's top edge.
    geometry_settled: Cell<bool>,
    // False until the frontend reports its startup layout settled (row at
    // resting width). Earlier plate sizes are mid-layout (tasks still
    // arriving); revealing on them shows a collapsed dock that snap-expands
    // on screen. The icon choreography plays after the reveal, on screen.
    startup_settled: Cell<bool>,
    // The frontend's entry choreography starts only after a hidden cold-start
    // reveal. Once it starts, obstruction/auto-hide changes are deferred until
    // the icons finish entering so the plate cannot retract beneath them.
    startup_reveal_active: Cell<bool>,
    // Logical visibility changes first put the dock surface in a prepared, off-screen
    // state. A generation-matched ack then starts its transform and the
    // independently-clocked native plate together; stale acks cannot reveal
    // either layer after a subsequent transition.
    reveal_generation: Cell<u64>,
    reveal_phase: Cell<RevealPhase>,
    // Diagnostics only: the last generation whose stream reached the plate,
    // so SURFBOARD_VIS_DEBUG can log one line per stream instead of per frame.
    last_streamed_generation: Cell<u64>,
    // Every hide re-arms the strip; if the pointer happens to sit inside it
    // the compositor replays `enter` immediately and the dock would bob
    // show/hide forever (reachable via edge reveals AND dodge obstruction
    // flicker). Strip enters within a beat of the hide are that replay, not a
    // human approach — swallow them.
    hidden_at: Cell<Option<std::time::Instant>>,
    // While the user drags the span/sensitivity sliders the otherwise
    // invisible strip paints itself so the geometry being tuned is visible.
    edge_hint_until: Cell<Option<std::time::Instant>>,
    edge_hint_geometry: Cell<(u32, u32, bool)>,
    // Current hint opacity (0..=1) and whether a frame-clock ticker is
    // animating it toward the state-derived target.
    edge_hint_alpha: Cell<f64>,
    edge_hint_ticking: Cell<bool>,
    // Raw exclusive zone as the frontend computed it. The tooltip helper
    // subtracts its zone from the frontend's bottom offset because a zone-0
    // surface rides on top of the plate's strut — which only exists while the
    // plate reserves space, so non-reserving modes must see zone 0.
    raw_zone: Cell<i32>,
    hide_timer: RefCell<Option<rt::TimerId>>,
    reveal_timer: RefCell<Option<rt::TimerId>>,
    edge_capture_timer: RefCell<Option<rt::TimerId>>,
    // Hover/visibility disagreement watchdog. Hover exits on the silhouette
    // test the moment motion says outside; visibility (pointer_inside)
    // deliberately waits for the real GDK crossing — which the compositor can
    // deliver late or drop while the input region is being replaced every
    // zoom-out frame under the departing pointer. 250ms of "hover says gone,
    // crossing never came" is not a state a present pointer can occupy
    // (presence re-seeds and cancels this), so resolve toward gone.
    pointer_gone_timer: RefCell<Option<rt::TimerId>>,
    edge_handoff_timer: RefCell<Option<rt::TimerId>>,
    plate_reveal_timer: RefCell<Option<rt::TimerId>>,
    reveal_finish_timer: RefCell<Option<rt::TimerId>>,
    /// When the frontend last streamed a live slide value. The finish timers are
    /// dead-frontend escape hatches, not deadlines — a ramp that starts late
    /// still deserves its whole slide, so they wait on silence, not on elapsed.
    last_slide_stream: Cell<Option<std::time::Instant>>,
}

impl DockVisibilityManager {
    #[allow(clippy::too_many_arguments)]
    fn new(
        config: Rc<RefCell<config::Config>>,
        webview: DockView,
        edge: edge::EdgeTrigger,
        plate: SurfaceChild,
        tooltip: SurfaceChild,
        tasks: Rc<RefCell<Vec<wl::Task>>>,
        icon_size: Rc<Cell<(i32, i32)>>,
        last_input: Rc<Cell<(i32, i32)>>,
        menu_open: Rc<RefCell<Option<String>>>,
        thumb_session: ThumbSession,
        stack_open: Rc<Cell<bool>>,
        dialog_open: Rc<RefCell<Option<DialogFlow>>>,
        settings_session: SettingsSlot,
    ) -> Self {
        let initial_geometry = {
            let visibility = &config.borrow().behavior.visibility;
            (
                visibility.edge_span_px,
                visibility.edge_sensitivity_px,
                visibility.edge_span_dynamic,
            )
        };
        Self(Rc::new(DockVisibilityInner {
            config,
            webview,
            edge,
            plate,
            tooltip,
            tasks,
            current_desktops: RefCell::new(HashSet::new()),
            showing_desktop: Cell::new(false),
            plate_size: Cell::new((0, 0)),
            icon_size,
            last_input,
            menu_open,
            thumb_session,
            stack_open,
            reorder_drag_active: Cell::new(false),
            dialog_open,
            settings_session,
            hidden: Cell::new(false),
            pointer_inside: Cell::new(false),
            hover_outside: Cell::new(true),
            obstructed: Cell::new(false),
            edge_revealed: Cell::new(false),
            edge_capture: Cell::new(EdgeRevealCapture::default()),
            edge_pointer_ownership: Cell::new(EdgePointerOwnership::default()),
            edge_pointer: Cell::new(None),
            edge_handoff_pending: Cell::new(false),
            edge_handoff_hole_open: Cell::new(false),
            edge_handoff_pointer_seeded: Cell::new(false),
            last_pointer_seed: Cell::new(None),
            surface_pointer_inside: Cell::new(false),
            last_icon_pointer: Cell::new(None),
            input_occlusions: RefCell::new(Vec::new()),
            edge_handoff_generation: Cell::new(0),
            drag_in_strip: Cell::new(false),
            drag_in_dock: Cell::new(false),
            drag_handoff_timer: RefCell::new(None),
            geometry_settled: Cell::new(false),
            startup_settled: Cell::new(false),
            startup_reveal_active: Cell::new(false),
            reveal_generation: Cell::new(0),
            reveal_phase: Cell::new(RevealPhase::Idle),
            last_streamed_generation: Cell::new(0),
            hidden_at: Cell::new(None),
            edge_hint_until: Cell::new(None),
            edge_hint_geometry: Cell::new(initial_geometry),
            edge_hint_alpha: Cell::new(0.0),
            edge_hint_ticking: Cell::new(false),
            raw_zone: Cell::new(0),
            hide_timer: RefCell::new(None),
            reveal_timer: RefCell::new(None),
            edge_capture_timer: RefCell::new(None),
            pointer_gone_timer: RefCell::new(None),
            edge_handoff_timer: RefCell::new(None),
            plate_reveal_timer: RefCell::new(None),
            reveal_finish_timer: RefCell::new(None),
            last_slide_stream: Cell::new(None),
        }))
    }

    fn hidden(&self) -> bool {
        self.0.hidden.get()
    }

    fn edge_ownership(&self) -> EdgePointerOwnership {
        self.0.edge_pointer_ownership.get()
    }

    fn edge_inside(&self) -> bool {
        self.edge_ownership().strip_inside
    }

    fn edge_owns_reveal(&self) -> bool {
        self.edge_ownership().owns_reveal()
    }

    fn icon_input_active(&self) -> bool {
        !self.hidden() && self.0.reveal_phase.get().icon_input_unlocked()
    }

    fn cancel_timer(slot: &RefCell<Option<rt::TimerId>>) {
        if let Some(source) = slot.borrow_mut().take() {
            source.remove();
        }
    }

    fn set_edge_capture(&self, capture: EdgeRevealCapture) {
        Self::cancel_timer(&self.0.edge_capture_timer);
        if self.0.edge_capture.replace(capture).until != capture.until {
            self.sync_edge_input();
        }
        if let Some(until) = capture.until {
            let manager = self.clone();
            *self.0.edge_capture_timer.borrow_mut() = Some(rt::timeout_once(
                until.saturating_duration_since(std::time::Instant::now()),
                move || {
                    manager.0.edge_capture_timer.borrow_mut().take();
                    if manager.0.edge_capture.get().until == Some(until) {
                        manager.set_edge_capture(EdgeRevealCapture::default());
                    }
                },
            ));
        }
    }

    fn begin_edge_capture(&self) {
        if !self.edge_inside()
            || self.0.drag_in_strip.get()
            || self.0.edge_capture.get().until.is_some()
        {
            return;
        }
        let settings = self.0.config.borrow().behavior.visibility.clone();
        if settings.edge_sensitivity_px as i32 >= EDGE_REVEAL_CAPTURE_PX {
            return;
        }
        self.set_edge_capture(EdgeRevealCapture::start(
            std::time::Instant::now(),
            settings.reveal_delay_ms,
            settings.animation_ms,
        ));
    }

    /// Both input surfaces are centered on their output's bottom edge with
    /// exclusive_zone(-1), so task geometry and pointer coordinates can be
    /// compared in global logical pixels, including on offset/scaled outputs.
    fn bottom_surface_bounds(window: &edge::EdgeTrigger) -> Option<visibility::Rect> {
        let monitor = window.monitor()?;
        Some(visibility::dock_rect(
            visibility::Rect { x: monitor.x, y: monitor.y, width: monitor.width, height: monitor.height },
            (window.width(), window.height()),
            0,
            true,
        ))
    }

    fn pointer_occluded(&self, window: &edge::EdgeTrigger, x: f64, y: f64) -> bool {
        let occlusions = self.0.input_occlusions.borrow();
        if occlusions.is_empty() {
            return false;
        }
        Self::bottom_surface_bounds(window).is_some_and(|bounds| {
            occlusions.iter().any(|rect| {
                rect.contains_point(f64::from(bounds.x) + x, f64::from(bounds.y) + y)
            })
        })
    }

    fn release_occluded_pointer(&self) {
        self.0.pointer_inside.set(false);
        self.0.edge_pointer_ownership.set(EdgePointerOwnership::default());
        self.0.edge_pointer.set(None);
        self.0.drag_in_strip.set(false);
        self.0.drag_in_dock.set(false);
        Self::cancel_timer(&self.0.drag_handoff_timer);
        Self::cancel_timer(&self.0.reveal_timer);
        self.cancel_edge_handoff();
        self.set_edge_capture(EdgeRevealCapture::default());
        // No native leave is guaranteed for a synthetic reveal seed. Retire
        // it explicitly when a covering window appears, even mid-handoff.
        self.send_pointer_left();
        self.reconcile();
    }

    /// Called by compositor snapshots, never by a polling timer. Cache the
    /// covering rectangles so ordinary task updates don't repaint the strip.
    fn refresh_input_occlusions(&self) {
        let occlusions = visibility::input_occlusions(
            &self.0.tasks.borrow(),
            &self.0.current_desktops.borrow(),
            self.0.showing_desktop.get(),
        );
        if *self.0.input_occlusions.borrow() == occlusions {
            return;
        }
        *self.0.input_occlusions.borrow_mut() = occlusions;
        let pointer_occluded = self
            .0
            .edge_pointer
            .get()
            .is_some_and(|(x, y)| self.pointer_occluded(&self.0.edge, x, y));
        if pointer_occluded {
            self.release_occluded_pointer();
        }
        self.sync_edge_input();
    }

    /// Derive the strip's input region from the current visibility state.
    /// Hidden: the configured band is the reveal trigger, briefly expanded
    /// after a pointer dwell starts. Edge-revealed (dock up
    /// but the pointer never reached it): the strip stays live so lingering
    /// at the screen edge holds the dock open — with a hole cut over the
    /// dock's own window so icon clicks at the very edge pass through.
    /// Otherwise: inert.
    fn sync_edge_input(&self) {
        let mut region = edge::Region::default();
        let width = self.0.edge.width().max(1);
        let height = self.0.edge.height().max(1);
        let band = edge_input_band(
            width,
            height,
            self.0.config.borrow().behavior.visibility.edge_sensitivity_px as i32,
            self.0.edge_capture.get().active(std::time::Instant::now()),
        );
        if self.hidden() {
            region.union_rectangle(band);
        } else if self.0.edge_revealed.get() {
            region.union_rectangle(band);
            // The hole matches the dock's interactive row — NOT the icon
            // window (max-zoom envelope, wide enough to swallow the strip)
            // and not the plate (its side padding would leave a dead margin
            // between strip and icons, forcing a long grace on every leave).
            // Fall back to the plate before the first Input arrives.
            // During reveal the last committed full strip owns the stationary
            // pointer. Only cut the hole after icon input is unlocked AND its
            // staged region has crossed the after-paint handoff. This guard is
            // deliberately here, rather than only at callers: a dynamic strip
            // resize emits its own sync callback.
            let hole_ready = edge_hole_ready(
                self.icon_input_active(),
                self.0.edge_handoff_pending.get(),
                self.0.edge_handoff_hole_open.get(),
            );
            if hole_ready {
                if let Some((left, hole_width)) = self.edge_hole(width) {
                    region.subtract_rectangle(edge::Rect::new(left, 0, hole_width, height));
                }
            }
        }
        if let Some(bounds) = Self::bottom_surface_bounds(&self.0.edge) {
            for blocked in self.0.input_occlusions.borrow().iter() {
                if let Some(overlap) = bounds.intersection(*blocked) {
                    region.subtract_rectangle(edge::Rect::new(
                        overlap.x - bounds.x,
                        overlap.y - bounds.y,
                        overlap.width,
                        overlap.height,
                    ));
                }
            }
        }
        self.0.edge.set_input_region(region);
        // The staged input region reaches the compositor on the next
        // surface commit, and this window never repaints on its own — force a
        // frame or the strip toggles silently no-op.
        self.0.edge.queue_draw();
    }

    fn update_icon_input(&self, width: i32, height: i32) {
        self.0.last_input.set((width, height));
        if !self.icon_input_active() {
            return;
        }
        // The lingering strip's hole follows the latest interactive width,
        // except while its cross-surface commit handoff still owns the region.
        self.sync_edge_input_if_lingering();
    }

    fn set_reorder_drag_active(&self, active: bool) {
        if self.0.reorder_drag_active.replace(active) == active {
            return;
        }
        if active {
            Self::cancel_timer(&self.0.hide_timer);
        }
        self.reconcile();
    }

    fn edge_hole(&self, edge_width: i32) -> Option<(i32, i32)> {
        let (input_width, _) = self.0.last_input.get();
        let dock_width = if input_width > 0 {
            input_width
        } else {
            self.0.plate_size.get().0
        };
        (dock_width > 0).then(|| {
            let width = dock_width.min(edge_width);
            ((edge_width - width) / 2, width)
        })
    }

    fn edge_pointer_as_icon_pointer(&self) -> Option<(f64, f64)> {
        let (x, y) = self.0.edge_pointer.get()?;
        let edge_width = self.0.edge.width().max(1);
        let edge_height = self.0.edge.height().max(1);
        let (left, hole_width) = self.edge_hole(edge_width)?;
        if x < f64::from(left) || x >= f64::from(left + hole_width) {
            return None;
        }
        let (icon_width, icon_height) = self.0.icon_size.get();
        if icon_width <= 0 || icon_height <= 0 {
            return None;
        }
        Some((
            x + f64::from((icon_width - edge_width) / 2),
            y + f64::from(icon_height - edge_height),
        ))
    }

    fn cancel_edge_handoff(&self) {
        self.0
            .edge_handoff_generation
            .set(self.0.edge_handoff_generation.get().wrapping_add(1));
        self.0.edge_pointer_ownership.set(
            self.edge_ownership().without_committed_icon(),
        );
        self.0.edge_handoff_pending.set(false);
        self.0.edge_handoff_hole_open.set(false);
        self.0.edge_handoff_pointer_seeded.set(false);
        Self::cancel_timer(&self.0.edge_handoff_timer);
    }

    fn expire_edge_handoff(&self, generation: u64) {
        if self.0.edge_handoff_generation.get() != generation
            || !self.0.edge_handoff_pending.replace(false)
        {
            return;
        }
        self.0.edge_handoff_hole_open.set(false);
        self.0.edge_handoff_pointer_seeded.set(false);
        // The reveal seeds magnification before icon input is live. If both
        // surfaces are empty when the cross-surface lease expires, no later
        // icon leave can retract that seed. Clear it here instead of leaving
        // the row pinned at peak until the hide-delay reset happens.
        if edge_hover_seed_abandoned(
            self.0.pointer_inside.get(),
            self.edge_ownership(),
            self.0.hover_outside.get(),
        ) {
            hover_debug("edge handoff expired empty — releasing reveal hover seed");
            self.send_pointer_left();
        }
        self.reconcile();
    }

    fn arm_empty_edge_exit_check(&self) {
        let reveal_generation = self.0.reveal_generation.get();
        let manager = self.clone();
        // Give a real strip -> icon crossing one frame to land. After that,
        // neither surface owning the pointer means exit, full stop: release
        // the handoff so visibility can hide immediately. Magnification is
        // presentation state and must never gate this decision.
        rt::timeout_once(std::time::Duration::from_millis(16), move || {
            if manager.0.reveal_generation.get() == reveal_generation
                && !manager.hidden()
                && manager.0.reveal_phase.get() == RevealPhase::Idle
                && edge_hover_seed_abandoned(
                    manager.0.pointer_inside.get(),
                    manager.edge_ownership(),
                    manager.0.hover_outside.get(),
                )
            {
                hover_debug("edge empty after input handoff — hiding now");
                manager.send_pointer_left();
                if manager.0.edge_handoff_pending.get() {
                    let handoff_generation = manager.0.edge_handoff_generation.get();
                    Self::cancel_timer(&manager.0.edge_handoff_timer);
                    manager.expire_edge_handoff(handoff_generation);
                }
            }
        });
    }

    /// Commit the restored icon input region before the Overlay trigger cuts
    /// its hole. `after-paint` is the first point at which GDK has submitted
    /// the icon surface's staged region; a timeout only bounds the logical
    /// handoff lease if the compositor never delivers the expected crossing.
    fn begin_edge_handoff(&self) {
        self.cancel_edge_handoff();
        let generation = self.0.edge_handoff_generation.get();
        self.0.edge_handoff_pending.set(true);

        // A QML dock surface leaves this window unrealized: the strip's frame
        // clock (a host surface on the same output) paces the handoff instead.
        if let Some(surface) = self.dock_surface() {
            let manager = self.clone();
            surface.connect_after_paint_once(move || manager.finish_edge_handoff_frame(generation));
            surface.queue_render();
        }

        // Visibility has already settled before this handoff begins; this
        // bounds a missing compositor crossing, it is not part of the reveal
        // animation. While the pointer is still in the strip, edge_leave
        // shortens the lease when it departs. A strip already empty here (it
        // left mid-slide, before the handoff existed) gets the short bound
        // directly: stationary over the dock, its enter lands within a few
        // frames of the region commit; gone, the full half second held
        // wants_hidden and read as the dock sticking open.
        let timeout_ms: u64 = if self.edge_inside() { 500 } else { 150 };
        let manager = self.clone();
        *self.0.edge_handoff_timer.borrow_mut() = Some(rt::timeout_once(
            std::time::Duration::from_millis(timeout_ms.into()),
            move || {
                manager.0.edge_handoff_timer.borrow_mut().take();
                manager.expire_edge_handoff(generation);
            },
        ));
    }

    fn finish_edge_handoff_frame(&self, generation: u64) {
        if self.0.edge_handoff_generation.get() != generation
            || !self.0.edge_handoff_pending.get()
            || self.hidden()
            || !self.0.edge_revealed.get()
        {
            return;
        }
        // This queues the overlay's later commit. The icon region was already
        // submitted in the frame whose after-paint signal brought us here.
        let pointer = self
            .edge_inside()
            .then(|| self.edge_pointer_as_icon_pointer())
            .flatten();
        if pointer.is_some() {
            self.0.edge_pointer_ownership.set(
                self.edge_ownership().icon_region_committed(generation),
            );
        }
        self.0.edge_handoff_hole_open.set(true);
        self.sync_edge_input();
        if let Some((x, y)) = pointer {
            self.0.edge_handoff_pointer_seeded.set(true);
            self.send_pointer_seed(x, y);
        }
        // Even if the pointer left the tiny trigger strip during the slide,
        // it may now be stationary over the icon window. Retain the bounded
        // lease until KWin delivers that enter instead of retracting between
        // the two surface commits.
    }

    fn sync_frontend(&self) {
        let hidden = self.hidden();
        let generation = match self.0.reveal_phase.get() {
            RevealPhase::Preparing(generation) | RevealPhase::Retracting(generation) => generation,
            _ => 0,
        };
        self.0
            .webview.call("setVisibilityState", &format!("{hidden}, {generation}"));
    }

    fn set_hidden(&self, hidden: bool) {
        if self.0.hidden.replace(hidden) == hidden {
            return;
        }
        hover_debug(&format!(
            "set_hidden({hidden}) obstructed={} pointer_inside={}",
            self.0.obstructed.get(),
            self.0.pointer_inside.get()
        ));
        if std::env::var_os("SURFBOARD_VIS_DEBUG").is_some() {
            let ms = vis_clock_ms();
            eprintln!(
                "[vis {ms}] set_hidden({hidden}) obstructed={} settled={} pointer={} edge={} plate={:?}",
                self.0.obstructed.get(),
                self.0.geometry_settled.get(),
                self.0.pointer_inside.get(),
                self.edge_inside(),
                self.0.plate_size.get(),
            );
        }
        let generation = self.0.reveal_generation.get().wrapping_add(1);
        self.0.reveal_generation.set(generation);
        Self::cancel_timer(&self.0.plate_reveal_timer);
        Self::cancel_timer(&self.0.reveal_finish_timer);
        if hidden {
            // Streamed hide: the frontend's slide clock walks both surfaces
            // down and acks with HideFinished. The plate's own ease stays
            // armed underneath as the dead-frontend fallback — its stale-
            // stream detection plus the timer below.
            self.0.reveal_phase.set(RevealPhase::Retracting(generation));
            self.0.edge_revealed.set(false);
            self.set_edge_capture(EdgeRevealCapture::default());
            self.0.hidden_at.set(Some(std::time::Instant::now()));
            self.cancel_edge_handoff();
            surface_send(&self.0.plate, "slidehold");
            surface_send(&self.0.plate, "hidden 1");
            // A dynamic trigger may have been intentionally frozen while the
            // dock was visible. It matters again now, so catch it up once.
            self.sync_edge_geometry();
            self.sync_edge_input();
            surface_send(&self.0.tooltip, "tooltip 0 0 1 1 0 _");
            self.sync_frontend();
            let duration = self
                .0
                .config
                .borrow()
                .behavior
                .visibility
                .animation_ms
                .saturating_add(250);
            self.0.last_slide_stream.set(None);
            self.arm_slide_deadline(generation, duration.into(), true);
            return;
        }

        // Prepare the dock surface without removing its off-screen transform. The plate
        // remains hidden until the host calls the frontend's synchronous start
        // method and that evaluation completes. Keep icon input inert even if
        // pre-armed zoom publishes new geometry during the visibility slide.
        self.0.reveal_phase.set(RevealPhase::Preparing(generation));
        if !self.0.edge_revealed.get() {
            self.set_edge_capture(EdgeRevealCapture::default());
            self.sync_edge_input();
        }
        self.sync_frontend();

        // A broken/reloaded frontend must not strand the dock without its
        // plate forever. Normal readiness takes a couple of surface frames (two
        // in the WebKit dock this was tuned on); this is a failure-only escape
        // hatch, deliberately beyond observed stalls.
        let manager = self.clone();
        *self.0.plate_reveal_timer.borrow_mut() = Some(rt::timeout_once(
            std::time::Duration::from_millis(1_500),
            move || {
                manager.0.plate_reveal_timer.borrow_mut().take();
                manager.force_plate_reveal(generation);
            },
        ));
    }

    fn request_plate_reveal(&self, generation: u64) {
        if self.hidden() || self.0.reveal_phase.get() != RevealPhase::Preparing(generation) {
            return;
        }
        self.0.reveal_phase.set(RevealPhase::Starting {
            generation,
            finished: false,
        });
        let args = self.frontend_reveal_start_args(generation);
        let manager = self.clone();
        self.0.webview.call_bool(
            "startVisibilityReveal",
            &args,
            move |started| {
                if started {
                    manager.start_plate_reveal(generation, true);
                } else if matches!(
                    manager.0.reveal_phase.get(),
                    RevealPhase::Starting {
                        generation: current,
                        finished: false,
                    } if current == generation
                ) {
                    manager.0.reveal_phase.set(RevealPhase::Preparing(generation));
                }
            },
        );
    }

    fn force_plate_reveal(&self, generation: u64) {
        let phase_matches = matches!(
            self.0.reveal_phase.get(),
            RevealPhase::Preparing(current)
                | RevealPhase::Starting {
                    generation: current,
                    ..
                } if current == generation
        );
        if self.hidden() || !phase_matches {
            return;
        }
        eprintln!(
            "[vis] warning: the dock did not answer reveal {generation} within 1.5 s; raising the plate without it"
        );
        let args = self.frontend_reveal_start_args(generation);
        self.0.webview.call("startVisibilityReveal", &args);
        self.start_plate_reveal(generation, false);
        self.request_dock_rescue("reveal-forced");
    }

    /// The plate went up without the dock's slide: ask the dock to bring
    /// its row (and, if startup has not run, its icons) with it. The dock
    /// reports what it did as `startuprescued`.
    fn request_dock_rescue(&self, reason: &str) {
        self.0
            .webview
            .call("startupRescue", &serde_json::to_string(reason).unwrap_or_default());
    }

    fn frontend_reveal_start_args(&self, generation: u64) -> String {
        // Only an actual pointer-driven edge reveal carries hover intent. A
        // reveal caused by the last obstructing window disappearing must stay
        // at rest until the pointer genuinely reaches the dock.
        let pointer = if self.0.edge_revealed.get() && self.edge_inside() {
            self.edge_pointer_as_icon_pointer()
                .filter(|(x, y)| x.is_finite() && y.is_finite())
        } else {
            None
        };
        let pointer_args =
            pointer.map_or_else(|| "null, null".to_string(), |(x, y)| format!("{x}, {y}"));
        format!("{generation}, {pointer_args}")
    }

    fn start_plate_reveal(&self, generation: u64, streamed: bool) {
        let finished_early = match self.0.reveal_phase.get() {
            RevealPhase::Preparing(current) if current == generation => false,
            RevealPhase::Starting {
                generation: current,
                finished,
            } if current == generation => finished,
            _ => return,
        };
        if self.hidden() {
            return;
        }
        self.0.reveal_phase.set(RevealPhase::Sliding(generation));
        Self::cancel_timer(&self.0.plate_reveal_timer);
        if streamed {
            // Prime streamed mode before the state flip so the plate cannot
            // run local-ease frames in the gap before the first slide frame.
            surface_send(&self.0.plate, "slidehold");
        }
        surface_send(&self.0.plate, "hidden 0");

        if finished_early {
            self.finish_visibility_reveal(generation);
            return;
        }
        let duration = self
            .0
            .config
            .borrow()
            .behavior
            .visibility
            .animation_ms
            .saturating_add(250);
        self.0.last_slide_stream.set(None);
        self.arm_slide_deadline(generation, duration.into(), false);
    }

    /// Force-completion backstop for a slide. It fires only when the frontend has
    /// gone quiet: while progress is still streaming, the deadline is pushed out
    /// by the remaining silence budget, so a ramp delayed past its nominal
    /// duration finishes on screen instead of being snapped from under itself.
    fn arm_slide_deadline(&self, generation: u64, delay_ms: u64, retracting: bool) {
        Self::cancel_timer(&self.0.reveal_finish_timer);
        let manager = self.clone();
        *self.0.reveal_finish_timer.borrow_mut() = Some(rt::timeout_once(
            std::time::Duration::from_millis(delay_ms),
            move || {
                manager.0.reveal_finish_timer.borrow_mut().take();
                let quiet = manager
                    .0
                    .last_slide_stream
                    .get()
                    .map(|at| at.elapsed().as_millis() as u64);
                match quiet {
                    Some(since) if since < SLIDE_SILENCE_MS => {
                        manager.arm_slide_deadline(
                            generation,
                            SLIDE_SILENCE_MS - since,
                            retracting,
                        );
                    }
                    _ if retracting => manager.finish_visibility_hide(generation),
                    _ => {
                        // The dock acks a reveal one frame after its slide;
                        // finishing it from here means the dock went quiet.
                        let sliding = manager.0.reveal_phase.get() == RevealPhase::Sliding(generation);
                        manager.finish_visibility_reveal(generation);
                        if sliding {
                            eprintln!(
                                "[vis] warning: the dock's reveal {generation} went quiet ({}); finished it without the dock",
                                quiet.map_or_else(|| "no slide frames at all".to_string(), |ms| format!("no frame for {ms} ms"))
                            );
                            manager.request_dock_rescue("reveal-quiet");
                        }
                    }
                }
            },
        ));
    }

    fn finish_visibility_reveal(&self, generation: u64) {
        match self.0.reveal_phase.get() {
            RevealPhase::Sliding(current) if current == generation => {}
            RevealPhase::Starting {
                generation: current,
                ..
            } if current == generation => {
                self.0.reveal_phase.set(RevealPhase::Starting {
                    generation,
                    finished: true,
                });
                return;
            }
            _ => return,
        }
        self.0.reveal_phase.set(RevealPhase::Idle);
        Self::cancel_timer(&self.0.reveal_finish_timer);
        host_vis_debug(&format!("reveal finished gen={generation}"));
        surface_send(&self.0.plate, "slidedone");
        if self.0.edge_revealed.get() {
            // Keep the trigger's old full-width region until the icon
            // surface has committed its restored input region.
            self.begin_edge_handoff();
            self.set_edge_capture(self.0.edge_capture.get().settled(std::time::Instant::now()));
        } else {
            self.sync_edge_input();
        }
        // An armed zoom whose pointer never arrives has no icon leave to
        // retract it. Check independently of the visibility handoff: a short
        // auto-hide grace can otherwise cancel that handoff before its timer
        // gets a chance to clear the stale frontend seed.
        self.arm_empty_edge_exit_check();
    }

    fn finish_visibility_hide(&self, generation: u64) {
        if self.0.reveal_phase.get() != RevealPhase::Retracting(generation) {
            return;
        }
        self.0.reveal_phase.set(RevealPhase::Idle);
        Self::cancel_timer(&self.0.reveal_finish_timer);
        host_vis_debug(&format!("hide finished gen={generation}"));
        surface_send(&self.0.plate, "slidedone");
    }

    /// Per-frame slide progress from the frontend's clock, straight through
    /// to the plate. Generation-gated so a stale stream (an aborted reveal, a
    /// replaced hide) cannot move the surface.
    fn relay_slide_progress(&self, generation: u64, progress: f64, travel: f64) {
        if !progress.is_finite() || !travel.is_finite() {
            return;
        }
        let live = match self.0.reveal_phase.get() {
            RevealPhase::Starting { generation: g, .. }
            | RevealPhase::Sliding(g)
            | RevealPhase::Retracting(g) => g == generation,
            _ => false,
        };
        if live {
            if self.0.last_streamed_generation.replace(generation) != generation {
                host_vis_debug(&format!(
                    "slide stream start gen={generation} p={progress:.3} travel={travel:.0}"
                ));
            }
            self.0.last_slide_stream.set(Some(std::time::Instant::now()));
            surface_send(
                &self.0.plate,
                &format!(
                    "slide {:.4} {:.2}",
                    progress.clamp(0.0, 1.0),
                    travel.max(0.0)
                ),
            );
        } else {
            host_vis_debug(&format!(
                "slide relay DROP gen={generation} p={progress:.3} phase={:?}",
                self.0.reveal_phase.get()
            ));
        }
    }

    fn held_open(&self) -> bool {
        // While the settings window is up the dock is the live preview for
        // every slider — unless the user opts out to watch the real hide
        // behavior while tuning it.
        let held_for_settings =
            self.settings_open() && self.0.config.borrow().behavior.visibility.settings_reveal;
        held_for_settings
            || self.0.menu_open.borrow().is_some()
            || self.0.thumb_session.borrow().is_some()
            || self.0.stack_open.get()
            || self.0.dialog_open.borrow().is_some()
    }

    fn wants_hidden(&self) -> bool {
        if self.0.pointer_inside.get() {
            return false;
        }
        // An internal reorder remains dock interaction even when its natural
        // arc leaves the resting silhouette. Do not retract underneath the
        // follower or its release spring; the frontend releases this lease only
        // after the real icon has taken the visual back.
        if self.0.reorder_drag_active.get() && !self.hidden() {
            return false;
        }
        if self.0.edge_handoff_pending.get() && !self.hidden() {
            return false;
        }
        if self.0.startup_reveal_active.get() && !self.hidden() {
            return false;
        }
        // Lingering in the strip beside a revealed dock counts as using it.
        // Gated on !hidden so a parked pointer never blocks hiding logic from
        // settling, and never reveals without the edge-dwell timer.
        if self.edge_owns_reveal() && !self.hidden() {
            return false;
        }
        // Same rule for a live drag hovering the strip or the dock, or crossing
        // from one to the other: it is using the dock even though no pointer
        // events say so.
        if (self.0.drag_in_strip.get()
            || self.0.drag_in_dock.get()
            || self.0.drag_handoff_timer.borrow().is_some())
            && !self.hidden()
        {
            return false;
        }
        match self.0.config.borrow().behavior.visibility.mode {
            config::VisibilityMode::AutoHide => true,
            config::VisibilityMode::DodgeWindows => {
                self.0.obstructed.get() || !self.dodge_ready()
            }
            config::VisibilityMode::AlwaysVisible | config::VisibilityMode::OnTop => false,
        }
    }

    /// Dodge can only judge obstruction once BOTH sides of the intersection
    /// are real: window geometry from the first snapshot AND the dock's own
    /// footprint from the frontend's first plate size. Until then a
    /// maximized window is invisible to a 0-size dock rect. The startup
    /// reveal must also be over — earlier plate sizes are mid-layout, and
    /// revealing on one shows a collapsed dock snap-expanding on screen.
    fn dodge_ready(&self) -> bool {
        self.0.geometry_settled.get()
            && self.0.startup_settled.get()
            && self.0.plate_size.get().0 > 0
    }

    fn set_startup_settled(&self) {
        if !self.0.startup_settled.replace(true) {
            self.reconcile();
        }
    }

    fn set_startup_reveal_active(&self) {
        if self.hidden() {
            return;
        }
        if self.0.startup_reveal_active.replace(true) {
            return;
        }
        Self::cancel_timer(&self.0.hide_timer);
        // A dead/reloaded frontend must not strand the dock open forever.
        // Normal choreography is bounded to roughly three seconds even with
        // the stagger cap, so five seconds is a failure-only escape hatch.
        let manager = self.clone();
        rt::timeout_once(std::time::Duration::from_secs(5), move || {
            if manager.0.startup_reveal_active.get() {
                manager.set_startup_complete();
            }
        });
    }

    fn set_startup_complete(&self) {
        if self.0.startup_reveal_active.replace(false) {
            self.reconcile();
        }
    }

    fn schedule_hide(&self) {
        Self::cancel_timer(&self.0.hide_timer);
        if !self.wants_hidden() {
            self.set_hidden(false);
            return;
        }
        let mut delay = self.0.config.borrow().behavior.visibility.hide_delay_ms;
        if self.0.edge_revealed.get() && self.0.reveal_phase.get() != RevealPhase::Idle {
            // Once a failed/abandoned handoff lease expires, retain a small
            // grace only while the dock is still travelling. Once reveal is
            // settled, a configured zero-delay hide must remain zero-delay.
            delay = delay.max(100);
        }
        if self.held_open() {
            delay = delay.max(50);
        }
        let manager = self.clone();
        *self.0.hide_timer.borrow_mut() = Some(rt::timeout_once(
            std::time::Duration::from_millis(delay.into()),
            move || {
                manager.0.hide_timer.borrow_mut().take();
                if !manager.wants_hidden() {
                    manager.set_hidden(false);
                } else if manager.held_open() {
                    manager.schedule_hide();
                } else {
                    manager.set_hidden(true);
                }
            },
        ));
    }

    fn reconcile(&self) {
        Self::cancel_timer(&self.0.reveal_timer);
        if self.hidden() {
            self.set_edge_capture(EdgeRevealCapture::default());
        }
        if self.wants_hidden() {
            self.schedule_hide();
        } else {
            Self::cancel_timer(&self.0.hide_timer);
            self.set_hidden(false);
            // The dock is staying up on its own merits; retire the
            // edge-reveal bookkeeping (and its hole-mode strip) — unless the
            // pointer is still lingering in the strip, which IS the merit.
            // Mid-slide, retirement would go inert on the strip and cut the
            // seed relay while it is the only pointer source; defer to Idle.
            if !self.edge_owns_reveal()
                && !self.0.edge_handoff_pending.get()
                && self.0.reveal_phase.get() == RevealPhase::Idle
            {
                self.retire_edge_reveal();
            }
        }
    }

    fn retire_edge_reveal(&self) {
        self.0.edge_pointer_ownership.set(
            self.edge_ownership().without_committed_icon(),
        );
        let was_revealed = self.0.edge_revealed.replace(false);
        self.set_edge_capture(EdgeRevealCapture::default());
        if was_revealed {
            self.sync_edge_input();
        }
    }

    fn pointer_enter(&self, x: f64, y: f64) {
        hover_debug(&format!(
            "enter {x:.0},{y:.0} hidden={} edge_inside={}",
            self.hidden(),
            self.edge_inside()
        ));
        // Trust a handoff seed only while it is fresh: after the hole commit
        // the strip stops seeing motion, so a seed older than a few frames may
        // no longer match where the pointer actually is. Stale -> reseed from
        // the enter coordinates instead of suppressing them.
        let handoff_pointer_seeded = self.0.edge_handoff_pointer_seeded.get()
            && self
                .0
                .last_pointer_seed
                .get()
                .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(50));
        Self::cancel_timer(&self.0.pointer_gone_timer);
        self.0.pointer_inside.set(true);
        self.0
            .edge_pointer_ownership
            .set(EdgePointerOwnership::default());
        self.cancel_edge_handoff();
        // Real crossings mean no drag session is live anymore; drop any drag
        // flags a missed drop-leave could have stranded (they would hold the
        // dock open forever).
        self.0.drag_in_strip.set(false);
        self.0.drag_in_dock.set(false);
        Self::cancel_timer(&self.0.drag_handoff_timer);
        Self::cancel_timer(&self.0.hide_timer);
        Self::cancel_timer(&self.0.reveal_timer);
        self.set_hidden(false);
        // The pointer reached the dock proper; retire the edge-reveal state
        // and its hole-mode strip so normal hover semantics take over.
        self.retire_edge_reveal();
        // A reveal can finish under a stationary pointer: the compositor
        // replays enter but the page never sees a mousemove, so seed it once.
        // The after-paint edge handoff normally did this with its latest
        // coordinate already; repeating it here introduces a tiny coordinate
        // discontinuity exactly as the reveal settles.
        if !handoff_pointer_seeded {
            self.send_pointer_seed(x, y);
        }
    }

    /// Every motion event the surface receives, which is not the same set as "the
    /// pointer is on the dock": while anything holds a pointer grab on us the
    /// compositor keeps routing motion here after the pointer has physically left,
    /// coordinates and all, and withholds the crossing until the grab ends. Measured
    /// with a context menu open (a separate LayerShellQt surface, so the grab is the
    /// button press that opened it): motion arrived at y = -181 while GDK's leave was
    /// still 0.4-3.0s away, and the magnification stayed on for that whole time.
    ///
    /// So the silhouette test happens here instead of waiting: the input region is
    /// exactly the area the compositor keeps pointer focus over when nothing is
    /// grabbing, so motion outside it means the pointer left. Edge-triggered, and
    /// deliberately hover-only — `pointer_inside`, and with it auto-hide, still
    /// follows the real crossings.
    fn pointer_motion(&self, x: f64, y: f64) {
        self.0.last_icon_pointer.set(Some((x, y)));
        let outside = !self.inside_silhouette(x, y);
        let committed_icon = self
            .edge_ownership()
            .committed_icon_generation
            .is_some();
        if committed_icon && !outside {
            // Motion delivered by the icon surface is stronger evidence than
            // the missing crossing: promote provisional handoff ownership to
            // the normal pointer lease immediately.
            self.pointer_enter(x, y);
            return;
        }
        if committed_icon {
            // The first motion after a dropped enter landed outside the live
            // dock silhouette. That is a real departure, so release the
            // provisional owner and let the configured hide policy run.
            self.cancel_edge_handoff();
        }
        if self.0.hover_outside.replace(outside) == outside {
            if committed_icon {
                self.reconcile();
            }
            return;
        }
        let (rw, rh) = self.0.last_input.get();
        let (ww, wh) = self.0.icon_size.get();
        hover_debug(&format!(
            "motion {x:.0},{y:.0} crossed silhouette, outside={outside} region={rw}x{rh} window={ww}x{wh}"
        ));
        if outside {
            self.send_pointer_left();
        } else {
            self.send_pointer_seed(x, y);
        }
        if committed_icon {
            self.reconcile();
        }
    }

    /// Is this motion coordinate inside the dock's own shape? The surface's
    /// last input rect (`input` w x h), centred horizontally on the bottom of
    /// the surface. Before either size is published
    /// there is no silhouette to be outside of, so the crossings have it alone.
    fn inside_silhouette(&self, x: f64, y: f64) -> bool {
        let (win_w, win_h) = self.0.icon_size.get();
        let (w, h) = self.0.last_input.get();
        if win_w <= 0 || win_h <= 0 || w <= 0 || h <= 0 {
            return true;
        }
        let iw = f64::from(w.clamp(1, win_w));
        let ih = f64::from(h.clamp(1, win_h));
        let left = ((f64::from(win_w) - iw) / 2.0).max(0.0);
        let top = (f64::from(win_h) - ih).max(0.0);
        x >= left && x <= left + iw && y >= top
    }

    fn send_pointer_seed(&self, x: f64, y: f64) {
        self.0.last_icon_pointer.set(Some((x, y)));
        Self::cancel_timer(&self.0.pointer_gone_timer);
        self.0.last_pointer_seed.set(Some(std::time::Instant::now()));
        self.0.hover_outside.set(false);
        self.0
            .webview.call("seedPointer", &format!("{x}, {y}"));
    }

    fn send_pointer_left(&self) {
        self.0.last_icon_pointer.set(None);
        self.0.hover_outside.set(true);
        self.0.webview.call("pointerLeft", "");
        Self::cancel_timer(&self.0.pointer_gone_timer);
        if self.0.pointer_inside.get() {
            let manager = self.clone();
            *self.0.pointer_gone_timer.borrow_mut() = Some(rt::timeout_once(
                std::time::Duration::from_millis(250),
                move || {
                    manager.0.pointer_gone_timer.borrow_mut().take();
                    if manager.0.hover_outside.get() && manager.0.pointer_inside.get() {
                        hover_debug(
                            "visibility watchdog: hover gone 250ms, crossing never came — \
                             releasing pointer_inside",
                        );
                        manager.0.pointer_inside.set(false);
                        manager.reconcile();
                    }
                },
            ));
        }
    }

    /// The icon window lost its surface: no crossing will come from it, so the
    /// pointer is off the dock (zoom and tooltip retract, the hide policy runs)
    /// until the window, mapped again, reports it.
    fn icon_surface_lost(&self) {
        hover_debug("icon surface lost");
        self.0.surface_pointer_inside.set(false);
        self.cancel_edge_handoff();
        self.0.pointer_inside.set(false);
        self.send_pointer_left();
        self.reconcile();
    }

    /// The QML surface's pointer, mapped onto the motion controller's calls:
    /// the first inside report is the enter, later ones motion.
    fn surface_pointer(&self, inside: bool, x: f64, y: f64) {
        match (inside, self.0.surface_pointer_inside.replace(inside)) {
            (true, false) => self.pointer_enter(x, y),
            (true, true) => self.pointer_motion(x, y),
            (false, true) => self.pointer_leave(),
            (false, false) => {}
        }
    }

    fn pointer_leave(&self) {
        hover_debug(&format!(
            "leave hidden={} edge_inside={}",
            self.hidden(),
            self.edge_inside()
        ));
        if !self.0.pointer_inside.get()
            && self
                .edge_ownership()
                .committed_icon_generation
                .is_some()
        {
            // An unpaired leave cannot disprove ownership of the stationary
            // coordinate that was inside the committed input region. A real
            // later motion resolves the provisional lease in pointer_motion.
            return;
        }
        self.0.pointer_inside.set(false);
        // Hand the frontend the crossing directly. Its own leave event is the same
        // event two hops later, and the WebKit dock could hold that one for seconds
        // under crossing churn (ZPR-29), leaving the row magnified with the pointer
        // long gone. This is the enter path's mirror image (see pointer_enter/seedPointer).
        // Usually redundant now: under a grab `pointer_motion` has already said this,
        // and without one the pointer crossed the silhouette on its way out.
        self.send_pointer_left();
        self.reconcile();
    }

    fn edge_enter(&self, x: f64, y: f64) {
        // Window updates and input-region commits are asynchronous; ignore a
        // crossing that was already queued for a now-covered part of the strip.
        if self.pointer_occluded(&self.0.edge, x, y) {
            return;
        }
        self.0.edge_pointer.set(Some((x, y)));
        self.0.edge_pointer_ownership.set(
            self.edge_ownership().strip_entered(),
        );
        if !self.hidden() {
            // Hole-mode strip: the pointer is lingering at the edge beside the
            // revealed dock — hold the reveal open like a dock hover would.
            Self::cancel_timer(&self.0.hide_timer);
            return;
        }
        if !self.0.config.borrow().behavior.visibility.can_hide() {
            return;
        }
        // Protect a real approach even during the brief replay cooldown:
        // waiting until its dwell timer is armed leaves rapid retries at 1px.
        self.begin_edge_capture();
        // The strip re-arms one commit after the hide; an enter that fast is
        // the compositor replaying focus for a pointer already parked there.
        // A deliberate leave clears the stamp so an instant retry still works.
        if let Some(at) = self.0.hidden_at.get() {
            let window = std::time::Duration::from_millis(150);
            let elapsed = at.elapsed();
            if elapsed < window {
                // A pointer that ARRIVES during the hide slide is
                // indistinguishable from a replay, and `enter` fires only
                // once — swallowing it outright leaves a dead strip under a
                // waiting pointer. Re-check when the window closes: still
                // there and still hidden reads as the start of a dwell.
                let manager = self.clone();
                rt::timeout_once(window - elapsed, move || {
                    if manager.hidden()
                        && manager.edge_inside()
                        && manager.0.config.borrow().behavior.visibility.can_hide()
                    {
                        manager.arm_reveal_timer();
                    }
                });
                return;
            }
        }
        self.arm_reveal_timer();
    }

    fn edge_motion(&self, x: f64, y: f64) {
        if self.pointer_occluded(&self.0.edge, x, y) {
            self.release_occluded_pointer();
            return;
        }
        if !self.edge_inside() {
            // Motion is enough to repair a dropped strip enter just as icon
            // motion repairs the other half of the handoff.
            self.edge_enter(x, y);
        } else {
            self.0.edge_pointer.set(Some((x, y)));
        }
        self.relay_edge_pointer();
    }

    /// While the strip is standing in for the icon surface — the reveal slide
    /// (icon input still locked) and the post-slide handoff lease — its motion
    /// is the only pointer truth there is. Forward it as seeds so an armed
    /// zoom tracks a scrubbing pointer through the slide instead of freezing
    /// at the arming coordinate and jumping at the compositor's enter.
    /// Throttled to roughly one seed per frame: an eval per motion event
    /// would be an eval storm on a high-rate mouse. Preparing is excluded —
    /// the frontend is still holding its off-screen state there.
    fn relay_edge_pointer(&self) {
        if self.hidden() || !self.0.edge_revealed.get() || !self.edge_inside() {
            return;
        }
        let in_flight = matches!(
            self.0.reveal_phase.get(),
            RevealPhase::Starting { .. } | RevealPhase::Sliding(_)
        ) || self.0.edge_handoff_pending.get();
        if !in_flight {
            return;
        }
        if self
            .0
            .last_pointer_seed
            .get()
            .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(8))
        {
            return;
        }
        if let Some((x, y)) = self.edge_pointer_as_icon_pointer() {
            self.send_pointer_seed(x, y);
        }
    }

    /// (Re)start the edge-dwell reveal countdown.
    fn arm_reveal_timer(&self) {
        Self::cancel_timer(&self.0.reveal_timer);
        self.begin_edge_capture();
        let delay = self.0.config.borrow().behavior.visibility.reveal_delay_ms;
        let manager = self.clone();
        *self.0.reveal_timer.borrow_mut() = Some(rt::timeout_once(
            std::time::Duration::from_millis(delay.into()),
            move || {
                manager.0.reveal_timer.borrow_mut().take();
                if manager.hidden()
                    && (manager.edge_inside() || manager.0.drag_in_strip.get())
                    && manager.0.config.borrow().behavior.visibility.can_hide()
                {
                    manager.0.edge_revealed.set(true);
                    manager.set_hidden(false);
                    manager.schedule_hide();
                }
            },
        ));
    }

    /// A drag entered the trigger strip: treat it like an edge dwell so
    /// holding a dragged item at the screen edge reveals the dock (no
    /// replay-swallow — DnD enters are always deliberate). The strip only has
    /// an input region while hidden or in hole mode, so fixed mode never gets
    /// here.
    fn drag_strip_enter(&self, x: f64, y: f64) {
        if self.pointer_occluded(&self.0.edge, x, y) {
            return;
        }
        self.0.drag_in_strip.set(true);
        Self::cancel_timer(&self.0.drag_handoff_timer);
        host_vis_debug(&format!(
            "drag strip enter hidden={} at={}",
            self.hidden(),
            vis_clock_ms()
        ));
        self.set_edge_capture(EdgeRevealCapture::default());
        if !self.hidden() {
            Self::cancel_timer(&self.0.hide_timer);
            return;
        }
        if !self.0.config.borrow().behavior.visibility.can_hide() {
            return;
        }
        self.arm_reveal_timer();
    }

    fn drag_strip_leave(&self) {
        self.0.drag_in_strip.set(false);
        host_vis_debug(&format!(
            "drag strip leave hidden={} dock={} at={}",
            self.hidden(),
            self.0.drag_in_dock.get(),
            vis_clock_ms()
        ));
        Self::cancel_timer(&self.0.reveal_timer);
        if !self.hidden() {
            self.await_drag_handoff();
        }
    }

    /// A drag is over the dock surface itself (revealed by the strip dwell, or
    /// the dock was already up): hold the reveal; the surface handles the drop.
    fn surface_drag(&self, inside: bool) {
        host_vis_debug(&format!(
            "drag dock inside={inside} hidden={} strip={} at={}",
            self.hidden(),
            self.0.drag_in_strip.get(),
            vis_clock_ms()
        ));
        if inside {
            self.drag_dock_enter();
        } else {
            self.drag_dock_leave();
        }
    }

    fn drag_dock_enter(&self) {
        self.0.drag_in_dock.set(true);
        Self::cancel_timer(&self.0.drag_handoff_timer);
        Self::cancel_timer(&self.0.hide_timer);
    }

    fn drag_dock_leave(&self) {
        self.0.drag_in_dock.set(false);
        if self.hidden() {
            self.reconcile();
        } else {
            self.await_drag_handoff();
        }
    }

    /// A drag left the strip or the dock surface while the dock is up. The
    /// other surface's enter may still be on its way: the strip's leave comes
    /// straight from the compositor, the dock surface's enter only once the
    /// QML surface relays it, so with a zero hide delay the dock hid under a
    /// drag rising from the strip to the icons. Hold for DRAG_HANDOFF_MS.
    fn await_drag_handoff(&self) {
        Self::cancel_timer(&self.0.drag_handoff_timer);
        if self.0.drag_in_strip.get() || self.0.drag_in_dock.get() {
            // The other surface has it already.
            self.reconcile();
            return;
        }
        Self::cancel_timer(&self.0.hide_timer);
        let manager = self.clone();
        *self.0.drag_handoff_timer.borrow_mut() = Some(rt::timeout_once(
            std::time::Duration::from_millis(DRAG_HANDOFF_MS),
            move || {
                manager.0.drag_handoff_timer.borrow_mut().take();
                manager.reconcile();
            },
        ));
    }

    fn edge_leave(&self) {
        self.0.edge_pointer_ownership.set(
            self.edge_ownership().strip_left(),
        );
        self.0.edge_pointer.set(None);
        self.set_edge_capture(EdgeRevealCapture::default());
        self.0.hidden_at.set(None);
        Self::cancel_timer(&self.0.reveal_timer);
        if !self.hidden() {
            if self.0.edge_handoff_pending.get() {
                // Finish the bounded handoff bookkeeping promptly after a
                // strip leave. If the hole commit already established icon
                // ownership, that ownership deliberately survives this timer;
                // otherwise a quick reveal-then-leave can hide normally.
                let generation = self.0.edge_handoff_generation.get();
                Self::cancel_timer(&self.0.edge_handoff_timer);
                let manager = self.clone();
                *self.0.edge_handoff_timer.borrow_mut() = Some(rt::timeout_once(
                    std::time::Duration::from_millis(150),
                    move || {
                        manager.0.edge_handoff_timer.borrow_mut().take();
                        manager.expire_edge_handoff(generation);
                    },
                ));
            }
            if self.0.reveal_phase.get() == RevealPhase::Idle
                && edge_hover_seed_abandoned(
                    self.0.pointer_inside.get(),
                    self.edge_ownership(),
                    self.0.hover_outside.get(),
                )
            {
                // Let a genuine strip -> icon crossing win one frame; if it
                // does not, visibility hides independently of zoom state.
                self.arm_empty_edge_exit_check();
            }
            // Leaving the hole-mode strip ends the edge dwell; fall back to
            // the normal grace-then-hide path.
            self.reconcile();
        }
    }

    fn set_raw_zone(&self, zone: i32) {
        self.0.raw_zone.set(zone);
        self.push_tooltip_zone();
    }

    fn push_tooltip_zone(&self) {
        let config = self.0.config.borrow();
        // KWin stacks the zone-0 tooltip surface on the plate's strut, whose
        // top always sits floating_margin above the raw zone (the plate's
        // docked-mode compensation keeps that invariant). Without a strut the
        // surface starts at the screen edge, so bake the same margin in as a
        // negative zone — the helper computes margin as `bottom - zone`.
        // The frontend's own tooltip gap is small and the helper's arrow
        // projects back toward the icon, so a host-side baseline provides the
        // designed clearance; the user offset is relative to it. The frontend
        // anchors the tooltip to the max-zoom envelope, so with magnification
        // the envelope headroom already contributes distance (5px reads
        // right), while a flat dock needs the full 10px from us.
        let zone = tooltip_zone(
            self.0.raw_zone.get(),
            config.behavior.visibility.reserves_space(),
            config.layout.floating_margin,
            config.layout.max_zoom,
            config.behavior.tooltip_offset_px,
        );
        surface_send(&self.0.tooltip, &format!("zone {zone}"));
    }

    fn settings_open(&self) -> bool {
        // Conservative on borrow contention: mid-mutation means the settings
        // machinery is live, treat as open.
        self.0
            .settings_session
            .try_borrow()
            .map(|session| session.is_some())
            .unwrap_or(true)
    }

    fn edge_hint_alpha(&self) -> f64 {
        self.0.edge_hint_alpha.get()
    }

    /// Ease the hint opacity toward its state-derived target (visible while a
    /// deadline is set), repainting each frame; parks itself when settled.
    fn ensure_hint_ticker(&self) {
        if self.0.edge_hint_ticking.replace(true) {
            return;
        }
        let manager = self.clone();
        let target = self.0.edge.clone();
        self.0.edge.add_tick_callback(move || {
            const STEP: f64 = 0.055; // full fade in ~300ms of 60Hz frames
            let goal = if manager.0.edge_hint_until.get().is_some() {
                1.0
            } else {
                0.0
            };
            let current = manager.0.edge_hint_alpha.get();
            let next = if (goal - current).abs() <= STEP {
                goal
            } else if goal > current {
                current + STEP
            } else {
                current - STEP
            };
            manager.0.edge_hint_alpha.set(next);
            target.queue_draw();
            if next == goal {
                manager.0.edge_hint_ticking.set(false);
                false
            } else {
                true
            }
        });
    }

    fn flash_edge_hint(&self) {
        // The hint only makes sense while the user is tuning; a preset applied
        // from the dock menu must not paint a band on screen.
        if !self.settings_open() {
            return;
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(900);
        self.0.edge_hint_until.set(Some(deadline));
        self.ensure_hint_ticker();
        // Every flash arms its own expiry and only the one matching the newest
        // deadline clears — no repoll chain that can die and strand the paint.
        let manager = self.clone();
        rt::timeout_once(std::time::Duration::from_millis(950), move || {
            if manager.0.edge_hint_until.get() == Some(deadline) {
                manager.clear_edge_hint();
            }
        });
    }

    fn clear_edge_hint(&self) {
        if self.0.edge_hint_until.replace(None).is_some() {
            self.ensure_hint_ticker();
        }
    }

    /// Show Desktop pulls every window off the screen, so a dock that dodged them
    /// has nothing left to dodge — it slides back in for the duration and re-dodges
    /// when the mode ends, which is what the Plasma panel does.
    fn update_showing_desktop(&self, showing: bool) {
        if self.0.showing_desktop.replace(showing) != showing {
            self.refresh_input_occlusions();
            self.refresh_obstruction();
        }
    }

    fn update_desktops(&self, desktops: &[wl::Desktop]) {
        *self.0.current_desktops.borrow_mut() = desktops
            .iter()
            .filter(|desktop| desktop.current)
            .map(|desktop| desktop.id.clone())
            .collect();
        let first_snapshot = !self.0.geometry_settled.replace(true);
        self.refresh_input_occlusions();
        self.refresh_obstruction();
        if first_snapshot {
            // The unsettled state counted as obstructed; now that geometry is
            // real, decide the true resting state (refresh only reconciles on
            // an obstruction FLIP, which a still-false verdict isn't).
            self.reconcile();
        }
    }

    /// A dodge dock that never hears from the window protocol must not stay
    /// hidden forever; after a grace window, treat geometry as settled.
    fn arm_settle_fallback(&self) {
        let manager = self.clone();
        rt::timeout_once(std::time::Duration::from_secs(2), move || {
            if !manager.0.geometry_settled.replace(true) {
                manager.reconcile();
            }
        });
        // The startup signal has a real sender (the frontend); this only
        // covers a dead/ancient frontend, so it can afford to outwait a slow
        // webview load rather than racing a normal startup.
        let manager = self.clone();
        rt::timeout_once(std::time::Duration::from_secs(6), move || {
            if !manager.0.startup_settled.get() {
                eprintln!("[vis] warning: no startupdone from the dock within 6 s; treating its startup as settled");
            }
            manager.set_startup_settled();
        });
    }

    fn sync_edge_input_if_lingering(&self) {
        if self.0.edge_revealed.get()
            && self.icon_input_active()
            && !self.0.edge_handoff_pending.get()
        {
            self.sync_edge_input();
        }
    }

    fn set_plate_size(&self, width: i32, height: i32) {
        let next = (width.max(1), height.max(1));
        let previous = self.0.plate_size.replace(next);
        // Magnification changes plate width every frame. A dynamically-sized
        // trigger must remain frozen while it owns an edge reveal; resizing
        // that 1px surface synthesizes a leave and, with zero hide delay,
        // retracts the dock before the pointer can be handed to the icons.
        let geometry_locked = edge_geometry_locked(
            self.0.edge_revealed.get(),
            self.icon_input_active(),
            self.0.edge_handoff_pending.get(),
        );
        if previous != next
            && self.0.config.borrow().behavior.visibility.edge_span_dynamic
            && !geometry_locked
        {
            self.sync_edge_geometry();
        }
        self.sync_edge_input_if_lingering();
        self.refresh_obstruction();
        if previous.0 == 0 {
            // First real footprint completes dodge readiness; refresh alone
            // only reconciles on an obstruction FLIP, which "still false" or
            // "was already assumed" isn't.
            self.reconcile();
        }
    }

    /// A host surface on the dock's output: the edge strip, beside the dock
    /// surface (which lives in its own process).
    fn dock_surface(&self) -> Option<edge::EdgeTrigger> {
        Some(self.0.edge.clone())
    }

    fn refresh_obstruction(&self) {
        let obstructed = (|| {
            let monitor = self.dock_surface()?.monitor()?;
            let config = self.0.config.borrow();
            let dock = visibility::dock_rect(
                visibility::Rect { x: monitor.x, y: monitor.y, width: monitor.width, height: monitor.height },
                self.0.plate_size.get(),
                config.layout.floating_margin.round() as i32,
                config.dock_mode.is_docked(),
            );
            Some(visibility::is_obstructed(
                &self.0.tasks.borrow(),
                &self.0.current_desktops.borrow(),
                dock,
                config.behavior.visibility.dodge_gap_px as i32,
                self.0.showing_desktop.get(),
            ))
        })()
        .unwrap_or(false);
        if std::env::var_os("SURFBOARD_VIS_DEBUG").is_some() {
            let tasks = self.0.tasks.borrow();
            let desktops = self.0.current_desktops.borrow();
            let sample: Vec<String> = tasks
                .iter()
                .take(6)
                .map(|task| {
                    format!(
                        "{}[{},{} {}x{} min={} desk={:?}]",
                        task.app_id,
                        task.geometry.x,
                        task.geometry.y,
                        task.geometry.width,
                        task.geometry.height,
                        task.minimized,
                        task.desktops,
                    )
                })
                .collect();
            eprintln!(
                "[vis] obstructed={obstructed} plate={:?} current_desktops={:?} tasks={} {}",
                self.0.plate_size.get(),
                desktops,
                tasks.len(),
                sample.join(" ")
            );
        }
        if self.0.obstructed.replace(obstructed) != obstructed {
            self.reconcile();
        }
    }

    /// Resize the strip window to the effective span: the configured width,
    /// or the live plate width when the span is dynamic.
    fn sync_edge_geometry(&self) {
        let settings = self.0.config.borrow().behavior.visibility.clone();
        let plate_width = self.0.plate_size.get().0;
        let span = if settings.edge_span_dynamic && plate_width > 1 {
            plate_width
        } else {
            settings.edge_span_px as i32
        };
        // The layer surface renegotiates its size in both directions.
        // Allocate the capture headroom before the pointer arrives. Expanding
        // only the input region avoids resize-generated leave events and keeps
        // strip-to-icon pointer coordinates stable throughout the reveal.
        let height = (settings.edge_sensitivity_px as i32).max(EDGE_REVEAL_CAPTURE_PX);
        self.0.edge.set_size(span, height);
    }

    fn apply_settings(&self) {
        let settings = self.0.config.borrow().behavior.visibility.clone();
        self.set_edge_capture(EdgeRevealCapture::default());
        self.sync_edge_geometry();
        let geometry = (
            settings.edge_span_px,
            settings.edge_sensitivity_px,
            settings.edge_span_dynamic,
        );
        if self.0.edge_hint_geometry.replace(geometry) != geometry {
            self.flash_edge_hint();
        }
        surface_send(
            &self.0.plate,
            &format!("reserve {}", u8::from(settings.reserves_space())),
        );
        surface_send(
            &self.0.plate,
            &format!("animation {}", settings.animation_ms),
        );
        self.push_tooltip_zone();
        self.refresh_obstruction();
        self.reconcile();
        self.sync_edge_input();
    }
}

/// The edge-reveal strip: an Overlay layer surface on the bottom edge, no
/// exclusive zone, no keyboard (src/edge.rs). Stay above the moving plate
/// until the icon input handoff finishes: covering fullscreen/Keep Above
/// windows are excluded from the strip's input region; lowering its layer
/// lets the plate steal the reveal dwell.
///
/// KWin types a layer surface from its NAMESPACE: LayerShellV1Window runs the
/// scope string through a fixed table ("dock", "desktop", "notification", …) and
/// anything unrecognised becomes WindowType::Normal. Normal is why the dock used
/// to fly away: Overview/Grid/Present Windows put every non-Dock window in their
/// heap and Peek at Desktop flung it to a screen corner. "dock" buys the
/// Plasma-panel treatment: excluded from the heap, drawn at its real position
/// and faded in place by the effect, skipped by Show Desktop. Every surfboard
/// surface uses it (the dock surface sets its own, stacks/ui/dock/shell.qml);
/// without it this invisible strip gets its own tile in the heap. Stacking is
/// unaffected (it follows the layer-shell layer), and so is the KWin window
/// class (the executable's name), so class-keyed effect rules still match.
fn create_edge_trigger(settings: &config::DockVisibilitySettings) -> edge::EdgeTrigger {
    let size = (
        settings.edge_span_px as i32,
        (settings.edge_sensitivity_px as i32).max(EDGE_REVEAL_CAPTURE_PX),
    );
    match edge::EdgeTrigger::new(size) {
        Some(edge) => edge,
        None => {
            eprintln!("[dock] the edge strip needs a Wayland session with wlr-layer-shell");
            std::process::exit(1);
        }
    }
}

/// The native surface helper `name` when `frontend` uses it; otherwise an
/// empty slot, which `surface_send` skips and whose missing stdout releases
/// the icons on the dock's Ready (src/icon_stacking.rs `plate_gone`).
fn spawn_frontend_helper(frontend: dock_frontend::DockFrontend, name: &str, capture_stdout: bool) -> SurfaceChild {
    if frontend.spawns(name) {
        spawn_surface_helper(name, capture_stdout)
    } else {
        Rc::new(RefCell::new(None))
    }
}

/// The GTK renderer of the plate and tooltip helpers when the user set none:
/// GTK's software renderer. The GL renderer held about 20 MiB of GPU memory
/// and PSS in each, and the tooltip's grew with use (65 MiB of VRAM seen);
/// with cairo: plate 38.5 -> 20.2 MiB, tooltip 40-47 -> 22.2 (PSS + VRAM +
/// GTT, live 2026-11-29), the plate's pixels identical in the rig, the
/// label's glyph edges a little different, neither told apart live, the
/// plate's resizes on screen no later. Only these helpers' processes get it:
/// apps launched from the dock inherit the host's environment.
const SURFACE_HELPER_GSK_RENDERER: &str = "cairo";

/// A native dock surface's command: its own executable name/KWin class, the
/// host's lines on stdin, and GTK's software renderer unless the user picked
/// one (`user_renderer`, the host's own GSK_RENDERER).
fn surface_helper_command(
    path: &std::path::Path,
    capture_stdout: bool,
    user_renderer: Option<&std::ffi::OsStr>,
) -> std::process::Command {
    let mut command = std::process::Command::new(path);
    command
        .stdin(std::process::Stdio::piped())
        .stdout(if capture_stdout {
            std::process::Stdio::piped()
        } else {
            std::process::Stdio::null()
        });
    if user_renderer.is_none_or(|renderer| renderer.is_empty()) {
        command.env("GSK_RENDERER", SURFACE_HELPER_GSK_RENDERER);
    }
    command
}

/// Spawn a native dock surface with its own executable name/KWin class.
fn spawn_surface_helper(name: &str, capture_stdout: bool) -> SurfaceChild {
    let Some(path) = paths::helper(name) else {
        eprintln!("[surface] could not locate {name}");
        return Rc::new(RefCell::new(None));
    };
    let user_renderer = std::env::var_os("GSK_RENDERER");
    let mut command = surface_helper_command(&path, capture_stdout, user_renderer.as_deref());
    match command.spawn() {
        Ok(child) => Rc::new(RefCell::new(Some(child))),
        Err(e) => {
            eprintln!("[surface] spawn {path:?} failed: {e}");
            Rc::new(RefCell::new(None))
        }
    }
}

fn surface_send(child: &SurfaceChild, line: &str) {
    use std::io::Write;
    if let Some(c) = child.borrow_mut().as_mut() {
        if let Some(stdin) = c.stdin.as_mut() {
            let _ = writeln!(stdin, "{line}");
            let _ = stdin.flush();
        }
    }
}

fn sync_surface_helpers(
    plate: &SurfaceChild,
    tooltip: &SurfaceChild,
    settings: &config::SurfaceSettings,
) {
    surface_send(
        plate,
        &format!("shape {} {}", settings.plate.radius, settings.plate.k),
    );
    let (red, green, blue) = settings.plate.background_rgb();
    surface_send(
        plate,
        &format!(
            "style {red} {green} {blue} {}",
            settings.plate.background_opacity
        ),
    );
    let (outer_red, outer_green, outer_blue) = settings.plate.outer_outline_rgb();
    let (inner_red, inner_green, inner_blue) = settings.plate.inner_outline_rgb();
    surface_send(
        plate,
        &format!(
            "outline {} {outer_red} {outer_green} {outer_blue} {inner_red} {inner_green} {inner_blue} {} {} {} {} {} {} {} {} {}",
            settings.plate.outline_style,
            settings.plate.glass_deep_depth,
            settings.plate.glass_deep_light,
            settings.plate.glass_rim_depth,
            settings.plate.glass_rim_light,
            settings.plate.glass_outer_width,
            settings.plate.glass_outer_opacity,
            u8::from(settings.plate.glass_outer_plus_darker),
            settings.plate.glass_outer_center_strength,
            settings.plate.glass_outer_corner_reach,
        ),
    );
    let t = &settings.tooltip;
    surface_send(
        tooltip,
        &format!(
            "shape {} {} {} {} {} {} {} {} {} {}",
            t.effective_radius(),
            t.arrow_height,
            t.arrow_half,
            t.shoulder,
            t.tip_radius,
            t.inset,
            t.feather,
            t.padding_x,
            t.padding_y,
            t.k,
        ),
    );
    let (red, green, blue) = t.background_rgb();
    surface_send(
        tooltip,
        &format!("style {red} {green} {blue} {}", t.background_opacity),
    );
    let (outer_red, outer_green, outer_blue) = t.outer_outline_rgb();
    let (inner_red, inner_green, inner_blue) = t.inner_outline_rgb();
    surface_send(
        tooltip,
        &format!(
            "outline {} {outer_red} {outer_green} {outer_blue} {inner_red} {inner_green} {inner_blue} {} {} {} {} {} {} {} {} {}",
            t.outline_style,
            t.glass_deep_depth,
            t.glass_deep_light,
            t.glass_rim_depth,
            t.glass_rim_light,
            t.glass_outer_width,
            t.glass_outer_opacity,
            u8::from(t.glass_outer_plus_darker),
            t.glass_outer_center_strength,
            t.glass_outer_corner_reach,
        ),
    );
}

fn sync_layout_helper(plate: &SurfaceChild, settings: &config::LayoutSettings) {
    surface_send(
        plate,
        &format!("margin {}", settings.floating_margin.round() as i32),
    );
}

fn sync_better_blur_settings(
    settings: &config::SurfaceSettings,
    docked: bool,
    popup_radius: f64,
) -> Result<(), String> {
    let t = &settings.tooltip;
    let values = [
        ("SquircleExponent", settings.plate.squircle_exponent()),
        ("PlateMaskInset", settings.plate.blur_mask_inset()),
        ("PointedTooltipRadius", t.effective_radius()),
        ("PointedTooltipSquircleExponent", t.squircle_exponent()),
        ("PointedTooltipArrowHeight", t.arrow_height),
        ("PointedTooltipArrowHalf", t.arrow_half),
        ("PointedTooltipShoulder", t.shoulder),
        ("PointedTooltipTipRadius", t.tip_radius),
        ("PointedTooltipInset", t.inset),
        ("PointedTooltipFeather", t.feather),
    ];
    for (key, value) in values {
        run_checked(
            "kwriteconfig6",
            &[
                "--file",
                "kwinrc",
                "--group",
                "Effect-better-blur-dx",
                "--key",
                key,
                &value.to_string(),
            ],
        )?;
    }

    let output = std::process::Command::new("kreadconfig6")
        .args([
            "--file",
            "kwinrc",
            "--group",
            "Effect-better-blur-dx",
            "--key",
            "WindowOverrides",
        ])
        .output()
        .map_err(|error| format!("kreadconfig6: {error}"))?;
    if !output.status.success() {
        return Err(format!("kreadconfig6 exited with {}", output.status));
    }
    let current = String::from_utf8_lossy(&output.stdout);
    let overrides =
        update_dock_blur_overrides(&current, settings.plate.blur_radius, popup_radius, docked);
    run_checked(
        "kwriteconfig6",
        &[
            "--file",
            "kwinrc",
            "--group",
            "Effect-better-blur-dx",
            "--key",
            "WindowOverrides",
            &overrides,
        ],
    )?;
    run_checked(
        "qdbus6",
        &[
            "org.kde.KWin",
            "/Effects",
            "org.kde.kwin.Effects.reconfigureEffect",
            "better_blur_dx",
        ],
    )
}

fn run_better_blur_preview_worker(
    receiver: async_channel::Receiver<config::SurfaceSettings>,
    status_tx: async_channel::Sender<SurfaceStatusEvent>,
    plate_blur: plate_blur::PlateBlur,
) {
    use zbus::blocking::{Connection, Proxy};

    const SERVICE: &str = "org.kde.KWin";
    const PATH: &str = "/org/kde/KWin/Effects/BetterBlurDX";
    const INTERFACE: &str = "org.kde.KWin.Effects.BetterBlurDX";

    let mut connection: Option<Connection> = None;
    let mut reported_unavailable = false;
    while let Ok(mut settings) = receiver.recv_blocking() {
        while let Ok(newer) = receiver.try_recv() {
            settings = newer;
        }
        // Every surface snapshot passes here; the plate's alpha-shaped blur
        // saturates at its fill and clips to its paint, so it follows each change.
        plate_blur.paint(plate_blur::PlatePaint {
            fill: settings.plate.background_opacity,
            inset: settings.plate.blur_mask_inset(),
        });
        if connection.is_none() {
            connection = Connection::session().ok();
        }
        let Some(bus) = connection.as_ref() else {
            let detail = "No session bus is available for Better Blur's live preview interface.";
            if !reported_unavailable {
                eprintln!("[surfaces] Better Blur preview unavailable: {detail}");
                reported_unavailable = true;
            }
            let _ = status_tx.send_blocking(SurfaceStatusEvent {
                channel: SurfaceStatusChannel::LivePreview,
                result: Err(detail.into()),
            });
            continue;
        };
        let result = Proxy::new(bus, SERVICE, PATH, INTERFACE).and_then(|proxy| {
            let tooltip = &settings.tooltip;
            proxy.call::<_, _, bool>(
                "previewDockSurfaces",
                &(
                    settings.plate.blur_radius,
                    settings.plate.blur_mask_inset(),
                    settings.plate.squircle_exponent(),
                    tooltip.effective_radius(),
                    tooltip.squircle_exponent(),
                    tooltip.arrow_height,
                    tooltip.arrow_half,
                    tooltip.shoulder,
                    tooltip.tip_radius,
                    tooltip.inset,
                    tooltip.feather,
                ),
            )
        });
        match result {
            Ok(true) => {
                reported_unavailable = false;
                let _ = status_tx.send_blocking(SurfaceStatusEvent {
                    channel: SurfaceStatusChannel::LivePreview,
                    result: Ok(
                        "The loaded Better Blur effect accepted the live dock SDF contract.".into(),
                    ),
                });
            }
            Ok(false) => {
                let detail = "The loaded Better Blur effect rejected the live dock SDF contract.";
                if !reported_unavailable {
                    eprintln!("[surfaces] Better Blur rejected preview geometry");
                    reported_unavailable = true;
                }
                let _ = status_tx.send_blocking(SurfaceStatusEvent {
                    channel: SurfaceStatusChannel::LivePreview,
                    result: Err(detail.into()),
                });
            }
            Err(error) => {
                let detail = format!("Better Blur live preview is unavailable: {error}");
                if !reported_unavailable {
                    eprintln!("[surfaces] Better Blur preview unavailable: {error}");
                    reported_unavailable = true;
                }
                let _ = status_tx.send_blocking(SurfaceStatusEvent {
                    channel: SurfaceStatusChannel::LivePreview,
                    result: Err(detail),
                });
            }
        }
    }
}

/// `popup_radius` is the thumbnail popup's corner (Settings → Window previews →
/// Popup appearance); its better-blur-dx row pairs it with the `pointed` mask
/// kind so the blur follows the popup's tooltip-style arrow. The row is the
/// last fallback: the host publishes the popup's shape over D-Bus
/// (`plate_blur`), which wins over it.
fn update_dock_blur_overrides(current: &str, radius: f64, popup_radius: f64, docked: bool) -> String {
    // Better Blur owns the fractional final-composite boundary. The exact-size
    // docked plate therefore needs a distinct mask whose lower radii are zero.
    let plate_mask = if docked { "squircle-flat" } else { "squircle" };
    let mut plate_found = false;
    let mut settings_found = false;
    let mut thumbs_found = false;
    let mut lines: Vec<String> = current
        .lines()
        .map(|line| {
            let mut fields: Vec<String> = line.split('\t').map(str::to_owned).collect();
            match fields.first().map(String::as_str) {
                Some("surfboard-plate") => {
                    fields.resize(6, String::new());
                    fields[1] = radius.to_string();
                    fields[5] = plate_mask.to_string();
                    plate_found = true;
                }
                Some("surfboard-settings-surface") => {
                    fields.resize(6, String::new());
                    fields[1] = settings_surface::RADIUS.to_string();
                    // Settings is the dock plate's squircle: Better Blur masks
                    // it with the plate's superellipse (SquircleExponent),
                    // with no inset (the plate's PlateMaskInset is its own).
                    fields[5] = "squircle".to_string();
                    settings_found = true;
                }
                Some("surfboard-thumbnailer") => {
                    fields.resize(6, String::new());
                    fields[1] = popup_radius.to_string();
                    fields[5] = "pointed".to_string();
                    thumbs_found = true;
                }
                _ => {}
            }
            fields.join("\t")
        })
        .collect();
    if !plate_found {
        lines.push(format!("surfboard-plate\t{}\t\t\t\t{}", radius, plate_mask));
    }
    if !settings_found {
        lines.push(format!(
            "surfboard-settings-surface\t{}\t\t\t\tsquircle",
            settings_surface::RADIUS
        ));
    }
    if !thumbs_found {
        lines.push(format!(
            "surfboard-thumbnailer\t{}\t\t\t\tpointed",
            popup_radius
        ));
    }
    lines.join("\n")
}

fn run_checked(program: &str, args: &[&str]) -> Result<(), String> {
    let status = std::process::Command::new(program)
        .args(args)
        .status()
        .map_err(|error| format!("{program}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} exited with {status}"))
    }
}

#[cfg(test)]
mod surface_settings_tests {
    use super::update_dock_blur_overrides;

    #[test]
    fn plate_override_update_preserves_every_unrelated_field_and_rule() {
        let current = "zed-editor\t10\t84\t\t\n\
surfboard-plate\t32\t\t130\t\tsquircle\n\
surfboard-tooltip\t\t\t\t\t";
        let updated = update_dock_blur_overrides(current, 27.5, 10.0, false);
        assert_eq!(
            updated,
            "zed-editor\t10\t84\t\t\n\
surfboard-plate\t27.5\t\t130\t\tsquircle\n\
surfboard-tooltip\t\t\t\t\t\n\
surfboard-settings-surface\t22\t\t\t\tsquircle\n\
surfboard-thumbnailer\t10\t\t\t\tpointed"
        );
    }

    #[test]
    fn settings_override_is_normalized_without_touching_other_fields() {
        let current = "surfboard-settings-surface\t7\t91\t88\t77\t\n\
surfboard-plate\t32\t\t\t\tsquircle";
        let updated = update_dock_blur_overrides(current, 30.0, 10.0, false);
        assert_eq!(
            updated,
            "surfboard-settings-surface\t22\t91\t88\t77\tsquircle\n\
surfboard-plate\t30\t\t\t\tsquircle\n\
surfboard-thumbnailer\t10\t\t\t\tpointed"
        );
    }

    #[test]
    fn docked_override_flattens_only_the_plate_mask() {
        let current = "surfboard-plate\t32\t\t\t\tsquircle\n\
surfboard-thumbnailer\t10\t\t\t\tpointed";
        let docked = update_dock_blur_overrides(current, 32.0, 10.0, true);
        assert!(docked.contains("surfboard-plate\t32\t\t\t\tsquircle-flat"));
        assert!(docked.contains("surfboard-thumbnailer\t10\t\t\t\tpointed"));
        // The popup's row follows its own corner radius.
        let rounder = update_dock_blur_overrides(&docked, 32.0, 14.5, true);
        assert!(rounder.contains("surfboard-thumbnailer\t14.5\t\t\t\tpointed"));
        assert!(rounder.contains("surfboard-plate\t32\t\t\t\tsquircle-flat"));

        let floating = update_dock_blur_overrides(&docked, 32.0, 10.0, false);
        assert!(floating.contains("surfboard-plate\t32\t\t\t\tsquircle\n"));
        assert!(!floating.contains("squircle-flat"));
    }
}

/// Restore the persisted dock float mode in the frontend (ZPR-9).
fn send_dock_mode(webview: &DockView, mode: config::DockMode) {
    let key = mode.as_str();
    webview.call("setMode", &format!("{key:?}"));
}

#[cfg(test)]
mod surface_helper_command_tests {
    use super::{surface_helper_command, SURFACE_HELPER_GSK_RENDERER};
    use std::ffi::OsStr;

    fn renderer(command: &std::process::Command) -> Option<Option<&OsStr>> {
        command.get_envs().find(|(key, _)| *key == OsStr::new("GSK_RENDERER")).map(|(_, value)| value)
    }

    #[test]
    fn helpers_render_in_software_unless_the_user_picked_a_renderer() {
        let path = std::path::Path::new("/usr/lib/surfboard/surfboard-tooltip");
        let unset = surface_helper_command(path, false, None);
        assert_eq!(renderer(&unset), Some(Some(OsStr::new(SURFACE_HELPER_GSK_RENDERER))));
        let empty = surface_helper_command(path, false, Some(OsStr::new("")));
        assert_eq!(renderer(&empty), Some(Some(OsStr::new("cairo"))));
        // The user's own choice reaches the helper as inherited, untouched.
        let chosen = surface_helper_command(path, true, Some(OsStr::new("vulkan")));
        assert_eq!(renderer(&chosen), None);
    }
}
