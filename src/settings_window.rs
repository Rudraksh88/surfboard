//! The Settings process, `surfboard --settings-surface <width> <height>`
//! (docs/qml-dock-port.md, slice 6). It owns the Settings window, its WebView
//! and the window chrome, and relays everything else to the host
//! (src/settings_view.rs has the protocol). It exits when the window closes,
//! taking its WebKit processes with it.
//!
//! Window commands the page posts (close, minimize, zoom, the overlay state)
//! are acted on here; every other page message goes to the host.

use std::cell::{Cell, RefCell};
use std::io::{BufRead, Write};
use std::rc::Rc;

use gdk::prelude::SurfaceExt;
use glib::translate::ToGlibPtr;
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, Application, ApplicationWindow};
use serde_json::Value;
use webkit6::prelude::*;
use webkit6::{UserContentManager, WebView};

use crate::config::SettingsWindowSettings;
use crate::{bridge, settings_shape, settings_surface, webhost};

unsafe extern "C" {
    fn gdk_wayland_toplevel_set_application_id(
        toplevel: *mut gdk::ffi::GdkToplevel,
        application_id: *const std::ffi::c_char,
    );
}

unsafe extern "C" {
    fn prctl(option: std::ffi::c_int, ...) -> std::ffi::c_int;
}
const PR_SET_NAME: std::ffi::c_int = 15;

/// Run the Settings window; `args` are what follows `--settings-surface`.
pub fn run(args: &[String]) -> glib::ExitCode {
    // Started through /proc/self/exe (src/settings_view.rs), the process is
    // named "exe"; take the dock's name, as when Settings lived in its process.
    unsafe { prctl(PR_SET_NAME, c"surfboard".as_ptr()) };
    let number = |index: usize, fallback: i32| {
        args.get(index).and_then(|value| value.parse().ok()).unwrap_or(fallback)
    };
    let requested = SettingsWindowSettings {
        width: number(0, settings_surface::DEFAULT_WIDTH),
        height: number(1, settings_surface::DEFAULT_HEIGHT),
    };
    // The dock's application id, as when Settings lived in the dock's process
    // (GTK applies it at the first map; the window then takes its own), but
    // without the single-instance handshake that would hand this start to the
    // running dock.
    let app = Application::builder()
        .application_id(crate::APP_ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| build(app, &requested));
    app.run_with_args::<&str>(&[])
}

/// One line to the host. A host that has gone away is noticed on stdin.
fn send(message: Value) {
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "{message}").and_then(|()| stdout.flush());
}

fn build(app: &Application, requested: &SettingsWindowSettings) {
    // Report the true EDID physical size to WebKit's DRM vblank monitor
    // (src/monitor_shim.rs) so it binds a real CRTC and renders at the
    // display's refresh rate instead of 60fps.
    crate::monitor_shim::init();
    crate::prepare_display();
    let content = UserContentManager::new();
    content.register_script_message_handler("settings", None);
    let webview = WebView::builder()
        .user_content_manager(&content)
        .web_context(&webhost::web_context())
        .build();
    webview.set_background_color(&gdk::RGBA::new(0.0, 0.0, 0.0, 0.0));
    webview.connect_context_menu(|_, _, _| true);
    if let Some(settings) = webkit6::prelude::WebViewExt::settings(&webview) {
        settings.set_enable_developer_extras(true);
        unlock_high_refresh(&settings);
    }

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Surfboard Settings")
        .default_width(requested.width)
        .default_height(requested.height)
        .decorated(false)
        .resizable(true)
        .build();
    webview.set_size_request(settings_surface::MIN_WIDTH, settings_surface::MIN_HEIGHT);
    window.set_child(Some(&webview));

    // Settings must be a real xdg-toplevel: unlike a layer-shell Overlay it can
    // move, minimize, participate in normal stacking, and get out of the user's
    // way. Its dedicated app id selects the compositor-owned Settings blur rule;
    // the client surface only supplies click-through rounded input corners.
    gtk4::prelude::WidgetExt::realize(&window);
    let initial_size = initial_size(&window, requested);
    window.set_default_size(initial_size.width, initial_size.height);
    let mask = attach_surface(&window);
    send(serde_json::json!({ "opened": {
        "width": initial_size.width,
        "height": initial_size.height,
        "mask": mask.is_some(),
    }}));

    // Keep only the last user-resized normal allocation. Configure events also
    // cover KWin zoom/tile operations, whose geometry must never replace the
    // restore size. The timer below only coalesces what the host writes to
    // disk; it is not part of rendering or compositor synchronization.
    let kept = Rc::new(RefCell::new(initial_size));
    let size_save_source: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    let user_resize = Rc::new(Cell::new(false));
    if let Some(surface) = window.surface() {
        {
            let kept = kept.clone();
            let size_save_source = size_save_source.clone();
            let user_resize = user_resize.clone();
            surface.connect_width_notify(move |surface| {
                queue_size_save(surface, &kept, &size_save_source, &user_resize);
            });
        }
        {
            let kept = kept.clone();
            let size_save_source = size_save_source.clone();
            let user_resize = user_resize.clone();
            surface.connect_height_notify(move |surface| {
                queue_size_save(surface, &kept, &size_save_source, &user_resize);
            });
        }
    }

    // WebKit owns the visible titlebar, so a capture-phase gesture hands only
    // its non-interactive header areas to the compositor's native move loop.
    // A custom WebView overlay temporarily blocks this gesture so its first
    // outside press can reach the DOM and dismiss it instead of moving the
    // window. The overlay sends its state through the existing settings bridge.
    let overlay_open = Rc::new(Cell::new(false));
    let drag = gtk4::GestureClick::new();
    drag.set_button(1);
    drag.set_propagation_phase(gtk4::PropagationPhase::Capture);
    // Last header press time (ms) for our own double-click detection — see below.
    let last_header_press = Rc::new(Cell::new(0u32));
    {
        let window = window.clone();
        let user_resize = user_resize.clone();
        let last_header_press = last_header_press.clone();
        let overlay_open = overlay_open.clone();
        drag.connect_pressed(move |gesture, _, x, y| {
            if overlay_open.get() {
                return;
            }
            let Some(device) = gesture.current_event_device() else {
                return;
            };
            let Some(surface) = window.surface() else {
                return;
            };
            let width = surface.width();
            let height = surface.height();
            let Ok(toplevel) = surface.dynamic_cast::<gdk::Toplevel>() else {
                return;
            };
            if let Some(edge) = resize_edge(x, y, width, height) {
                user_resize.set(true);
                toplevel.begin_resize(
                    edge,
                    Some(&device),
                    gesture.current_button() as i32,
                    x,
                    y,
                    gesture.current_event_time(),
                );
                gesture.set_state(gtk4::EventSequenceState::Claimed);
                return;
            }
            if !drag_handle(x, y, width) {
                return;
            }
            // Double-click the header to toggle zoom (vertical maximize), like a
            // macOS titlebar. begin_move grabs the pointer compositor-side and
            // resets GtkGestureClick's own press counter, so n_press never sees
            // the second click — time it ourselves instead.
            let now = gesture.current_event_time();
            let prev = last_header_press.replace(now);
            if now.wrapping_sub(prev) < 400 {
                last_header_press.set(0);
                user_resize.set(false);
                zoom();
                gesture.set_state(gtk4::EventSequenceState::Claimed);
                return;
            }
            toplevel.begin_move(
                &device,
                gesture.current_button() as i32,
                x,
                y,
                gesture.current_event_time(),
            );
            gesture.set_state(gtk4::EventSequenceState::Claimed);
        });
    }
    {
        let user_resize = user_resize.clone();
        drag.connect_released(move |_, _, _, _| user_resize.set(false));
    }
    webview.add_controller(drag);

    {
        let window = window.clone();
        let user_resize = user_resize.clone();
        let overlay_open = overlay_open.clone();
        content.connect_script_message_received(Some("settings"), move |_, value| {
            let raw = value.to_str().to_string();
            let Some(command) = bridge::parse_settings(&raw) else {
                return;
            };
            match command {
                bridge::SettingsCommand::Close => window.close(),
                bridge::SettingsCommand::Minimize => window.minimize(),
                bridge::SettingsCommand::Zoom => {
                    // KWin owns maximize state and the corresponding restore
                    // geometry; requests are serialized by the zoom worker.
                    user_resize.set(false);
                    zoom();
                }
                bridge::SettingsCommand::OverlayState { open } => overlay_open.set(open),
                command => {
                    if matches!(command, bridge::SettingsCommand::Ready) {
                        overlay_open.set(false);
                    }
                    if let Ok(message) = serde_json::from_str::<Value>(&raw) {
                        send(serde_json::json!({ "msg": message }));
                    }
                }
            }
        });
    }

    {
        let kept = kept.clone();
        let size_save_source = size_save_source.clone();
        let user_resize = user_resize.clone();
        window.connect_close_request(move |window| {
            if let Some(source) = size_save_source.borrow_mut().take() {
                source.remove();
            }
            if let Some(surface) = window.surface() {
                if user_resize.replace(false) {
                    capture_size(&surface, &kept);
                }
            }
            // The last kept size goes with the close, so a resize still inside
            // the coalescing window is not lost.
            let size = kept.borrow().clone();
            send(serde_json::json!({ "size": [size.width, size.height] }));
            send(serde_json::json!({ "closing": true }));
            glib::Propagation::Proceed
        });
    }

    // Host → window. The host closing its end (it exited) closes the window.
    {
        let (tx, rx) = async_channel::unbounded::<String>();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines() {
                let Ok(line) = line else {
                    break;
                };
                if tx.send_blocking(line).is_err() {
                    break;
                }
            }
        });
        let window = window.downgrade();
        let webview = webview.downgrade();
        glib::spawn_future_local(async move {
            while let Ok(line) = rx.recv().await {
                let (Some(window), Some(webview)) = (window.upgrade(), webview.upgrade()) else {
                    return;
                };
                receive(&line, &window, &webview);
            }
            if let Some(window) = window.upgrade() {
                window.close();
            }
        });
    }

    webview.load_uri(&webhost::page_url("settings.html"));
    window.present();
    // GtkWindow's first `present()` reapplies the GtkApplication id while it
    // maps the toplevel. Restore the intentional per-window id after that map;
    // KWin then emits the matching app-id change to task management and Better
    // Blur.
    let _ = set_application_id(&window);
    eprintln!("[settings] opened the Settings window in its own process");
    if let Some(delay) = std::env::var("SURFBOARD_SETTINGS_AUTOCLOSE_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
    {
        glib::timeout_add_local_once(std::time::Duration::from_millis(delay), move || {
            window.close();
        });
    }
}

/// WebKitGTK clamps page rendering updates (rAF, CSS animations, compositing) to
/// ~60fps by default via the internal `PreferPageRenderingUpdatesNear60FPSEnabled`
/// feature — even on a 120Hz panel. GDK reports the true refresh, but the WebProcess
/// runs its rendering-update scheduler at the clamped 60. Turn the feature off so the
/// page animates at the display's real refresh rate. Best-effort: no-op if this
/// WebKit build doesn't expose the feature.
fn unlock_high_refresh(settings: &webkit6::Settings) {
    let Some(features) = webkit6::Settings::all_features() else {
        eprintln!("[refresh] no WebKit feature list; leaving refresh at default");
        return;
    };
    let mut disabled = false;
    for i in 0..features.length() {
        let Some(feature) = features.get(i) else {
            continue;
        };
        let id = feature
            .identifier()
            .map(|g| g.to_string())
            .unwrap_or_default();
        // matches PreferPageRenderingUpdatesNear60FPSEnabled
        if id.to_lowercase().contains("60fps") {
            settings.set_feature_enabled(&feature, false);
            eprintln!("[refresh] disabled '{id}' -> render at display refresh rate");
            disabled = true;
        }
    }
    if !disabled {
        eprintln!("[refresh] no 60fps-clamp feature found; nothing to unlock");
    }
}

fn receive(line: &str, window: &ApplicationWindow, webview: &WebView) {
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return;
    };
    if message.get("present").is_some() {
        window.present();
        return;
    }
    let Some(entry) = message.get("call").and_then(Value::as_str) else {
        return;
    };
    let args = message
        .get("args")
        .and_then(Value::as_array)
        .map(|args| args.iter().map(Value::to_string).collect::<Vec<_>>().join(", "))
        .unwrap_or_default();
    let script = guarded_call(entry, &args);
    webview.evaluate_javascript(&script, None, None, None::<&gio::Cancellable>, |_| {});
}

/// The page guard the host's pushes have always used: a call made before the
/// page defines its entry is dropped.
fn guarded_call(entry: &str, args: &str) -> String {
    format!("window.__settings && window.__settings.{entry} && window.__settings.{entry}({args});")
}

struct SurfaceMask {
    surface: gdk::Surface,
    last_size: Cell<(i32, i32)>,
}

impl SurfaceMask {
    fn apply_current_geometry(&self) {
        self.apply_geometry(self.surface.width(), self.surface.height());
    }

    fn apply_geometry(&self, width: i32, height: i32) {
        if width <= 0 || height <= 0 {
            return;
        }
        if self.last_size.replace((width, height)) == (width, height) {
            return;
        }
        let shape = settings_shape::Shape {
            radius: settings_surface::RADIUS,
            k: settings_surface::CIRCLE_K,
            flat_bottom: false,
        }
        .normalized();
        let spans = settings_shape::region_spans(width, height, &shape);
        let input = gtk4::cairo::Region::create();
        for span in &spans {
            let _ = input.union_rectangle(&gtk4::cairo::RectangleInt::new(
                span.x,
                span.y,
                span.width,
                span.height,
            ));
        }
        self.surface.set_input_region(&input);
        self.surface.queue_render();
    }
}

fn set_application_id(window: &ApplicationWindow) -> Option<()> {
    let surface = window.surface()?;
    let toplevel = surface.clone().dynamic_cast::<gdk::Toplevel>().ok()?;
    unsafe {
        gdk_wayland_toplevel_set_application_id(
            toplevel.to_glib_none().0,
            b"surfboard-settings-surface\0".as_ptr().cast(),
        );
    }
    Some(())
}

fn attach_surface(window: &ApplicationWindow) -> Option<Rc<SurfaceMask>> {
    let surface = window.surface()?;
    // The dedicated app id lets Better Blur force this ordinary toplevel while
    // the dock's giant transparent window remains excluded by process name.
    set_application_id(window)?;

    // Better Blur owns this app-id's blur region and tracks it from KWin's live
    // contentsRect. The client only maintains the rounded click-through input
    // corners required by our undecorated custom frame.
    let state = Rc::new(SurfaceMask {
        surface: surface.clone(),
        last_size: Cell::new((0, 0)),
    });
    state.apply_current_geometry();
    surface.queue_render();

    // Only the rounded input mask is size-specific. Blur deliberately is not:
    // tying it to these notifications races KWin's surface commit and produces
    // a one-frame old-size blur during discrete geometry changes.
    {
        let state = state.clone();
        surface.connect_width_notify(move |_| state.apply_current_geometry());
    }
    {
        let state = state.clone();
        surface.connect_height_notify(move |_| state.apply_current_geometry());
    }
    Some(state)
}

fn initial_size(window: &ApplicationWindow, requested: &SettingsWindowSettings) -> SettingsWindowSettings {
    let mut size = requested.clone();
    size.normalize();
    let Some(surface) = window.surface() else {
        return size;
    };
    let display = surface.display();
    let monitor = display.monitor_at_surface(&surface).or_else(|| {
        display
            .monitors()
            .item(0)
            .and_then(|item| item.downcast::<gdk::Monitor>().ok())
    });
    if let Some(monitor) = monitor {
        let geometry = monitor.geometry();
        // GDK does not expose KWin's reserved work area on Wayland. Leave a
        // conservative placement margin; KWin performs the final constraint.
        let max_width = (geometry.width() - 48).max(settings_surface::MIN_WIDTH);
        let max_height = (geometry.height() - 80).max(settings_surface::MIN_HEIGHT);
        size.width = size.width.min(max_width);
        size.height = size.height.min(max_height);
    }
    size
}

/// macOS-style zoom for the Settings toplevel: ask KWin to toggle vertical
/// maximize while retaining the normal geometry it already owns. Wayland
/// clients cannot move themselves, so the compositor is the only reliable
/// place to implement this operation.
const ZOOM_SCRIPT: &str = r#"
const targetPid = __PID__;
for (const w of workspace.windowList()) {
    if (w.pid !== targetPid) continue;
    if (w.resourceClass !== "surfboard-settings-surface" &&
        w.caption !== "Surfboard Settings") continue;
    const verticallyMaximized = (w.maximizeMode & 1) !== 0;
    const horizontallyMaximized = (w.maximizeMode & 2) !== 0;
    w.setMaximize(!verticallyMaximized, horizontallyMaximized);
    break;
}
"#;

static ZOOM_WORKER: std::sync::OnceLock<std::sync::mpsc::Sender<()>> = std::sync::OnceLock::new();

fn zoom() {
    let worker = ZOOM_WORKER.get_or_init(|| {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // KWin script names are process-global. One FIFO worker preserves
            // every rapid zoom/restore press without concurrent unload/load
            // races or an unbounded number of short-lived threads.
            while receiver.recv().is_ok() {
                if let Err(error) = run_zoom_script() {
                    eprintln!("[settings] zoom failed: {error}");
                }
            }
        });
        sender
    });
    if worker.send(()).is_err() {
        eprintln!("[settings] zoom worker stopped");
    }
}

fn run_zoom_script() -> Result<(), String> {
    use zbus::blocking::{Connection, Proxy};

    let pid = std::process::id();
    let script_name = format!("surfboard-settings-zoom-{pid}");
    let path = std::env::temp_dir().join(format!("{script_name}.js"));
    let source = ZOOM_SCRIPT.replace("__PID__", &pid.to_string());
    std::fs::write(&path, source).map_err(|error| format!("write {}: {error}", path.display()))?;
    let connection = Connection::session().map_err(|error| format!("session bus: {error}"))?;
    let scripting = Proxy::new(
        &connection,
        "org.kde.KWin",
        "/Scripting",
        "org.kde.kwin.Scripting",
    )
    .map_err(|error| format!("scripting proxy: {error}"))?;
    // A stale registration from an interrupted run would fail loadScript.
    let _: Result<bool, _> = scripting.call("unloadScript", &(&script_name,));
    let id: i32 = scripting
        .call(
            "loadScript",
            &(path.to_string_lossy().as_ref(), script_name.as_str()),
        )
        .map_err(|error| format!("loadScript: {error}"))?;
    let script = Proxy::new(
        &connection,
        "org.kde.KWin",
        format!("/Scripting/Script{id}"),
        "org.kde.kwin.Script",
    )
    .map_err(|error| format!("script proxy: {error}"))?;
    script
        .call::<_, _, ()>("run", &())
        .map_err(|error| format!("run: {error}"))?;
    script
        .call::<_, _, ()>("stop", &())
        .map_err(|error| format!("stop: {error}"))?;
    Ok(())
}

/// Keep the surface's size if it is a normal allocation the user could restore
/// to. Returns whether it changed.
fn capture_size(surface: &gdk::Surface, kept: &RefCell<SettingsWindowSettings>) -> bool {
    if let Ok(toplevel) = surface.clone().dynamic_cast::<gdk::Toplevel>() {
        let state = toplevel.state();
        if state.intersects(gdk::ToplevelState::MAXIMIZED | gdk::ToplevelState::FULLSCREEN) {
            return false;
        }
    }
    let width = surface.width();
    let height = surface.height();
    if width < settings_surface::MIN_WIDTH || height < settings_surface::MIN_HEIGHT {
        return false;
    }
    let mut kept = kept.borrow_mut();
    let previous = kept.clone();
    kept.set(width, height);
    *kept != previous
}

fn queue_size_save(
    surface: &gdk::Surface,
    kept: &Rc<RefCell<SettingsWindowSettings>>,
    pending: &Rc<RefCell<Option<glib::SourceId>>>,
    user_resize: &Rc<Cell<bool>>,
) {
    // Configure events also include maximize, tiling and programmatic zoom.
    // Only an explicit resize begun from our custom frame is normal geometry.
    if !user_resize.get() {
        return;
    }
    if !capture_size(surface, kept) {
        return;
    }
    if let Some(source) = pending.borrow_mut().take() {
        source.remove();
    }
    let kept = kept.clone();
    let pending_for_timeout = pending.clone();
    let user_resize = user_resize.clone();
    let source = glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || {
        pending_for_timeout.borrow_mut().take();
        user_resize.set(false);
        let size = kept.borrow().clone();
        send(serde_json::json!({ "size": [size.width, size.height] }));
    });
    *pending.borrow_mut() = Some(source);
}

fn resize_edge(x: f64, y: f64, width: i32, height: i32) -> Option<gdk::SurfaceEdge> {
    const EDGE: f64 = 7.0;
    const CORNER: f64 = 13.0;
    let corner_west = x >= 0.0 && x < CORNER;
    let corner_east = x <= width as f64 && x > width as f64 - CORNER;
    let corner_north = y >= 0.0 && y < CORNER;
    let corner_south = y <= height as f64 && y > height as f64 - CORNER;
    match (corner_north, corner_south, corner_west, corner_east) {
        (true, _, true, _) => return Some(gdk::SurfaceEdge::NorthWest),
        (true, _, _, true) => return Some(gdk::SurfaceEdge::NorthEast),
        (_, true, true, _) => return Some(gdk::SurfaceEdge::SouthWest),
        (_, true, _, true) => return Some(gdk::SurfaceEdge::SouthEast),
        _ => {}
    }
    let west = x >= 0.0 && x < EDGE;
    let east = x <= width as f64 && x > width as f64 - EDGE;
    let north = y >= 0.0 && y < EDGE;
    let south = y <= height as f64 && y > height as f64 - EDGE;
    match (north, south, west, east) {
        (true, _, _, _) => Some(gdk::SurfaceEdge::North),
        (_, true, _, _) => Some(gdk::SurfaceEdge::South),
        (_, _, true, _) => Some(gdk::SurfaceEdge::West),
        (_, _, _, true) => Some(gdk::SurfaceEdge::East),
        _ => None,
    }
}

fn drag_handle(x: f64, y: f64, width: i32) -> bool {
    // The whole top strip (sidebar brand row + content topbar) is chrome you
    // can grab to move the window — except the traffic-light cluster, which
    // must never begin a move, and the overlay-scrollbar lane on the far right.
    //
    // Cluster geometry (CSS): sidebar left-pad 14 + .window-chrome margin-left
    // 10 puts the first 15px dot at x≈24; three dots + two 9px gaps end at
    // x≈87, vertical band y≈23–38. Pad to a 96×52 keep-out so the right edge
    // of the green (zoom) dot no longer falls inside the drag region.
    // Must match .topbar height exactly: the section scroller starts at 76px
    // and its first group header carries a reset button — a padded band
    // (formerly 94) sat over it and claimed its clicks for begin_move.
    const HEADER_BOTTOM: f64 = 76.0;
    const LIGHTS_RIGHT: f64 = 96.0;
    const LIGHTS_BOTTOM: f64 = 52.0;
    const SCROLLBAR_LANE: f64 = 20.0;
    if y < 0.0 || y >= HEADER_BOTTOM {
        return false;
    }
    if x < 0.0 || x >= width as f64 - SCROLLBAR_LANE {
        return false;
    }
    !(x < LIGHTS_RIGHT && y < LIGHTS_BOTTOM)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarded_call_matches_the_page_guard() {
        assert_eq!(
            guarded_call("applySnapshot", "{\"a\":1}"),
            "window.__settings && window.__settings.applySnapshot && window.__settings.applySnapshot({\"a\":1});"
        );
    }

    #[test]
    fn drag_regions_exclude_controls_and_scrollbar() {
        // draggable: content topbar, sidebar brand row, far-right empty topbar
        assert!(drag_handle(300.0, 40.0, 900));
        assert!(drag_handle(120.0, 30.0, 900));
        assert!(drag_handle(850.0, 40.0, 900));
        assert!(drag_handle(250.0, 40.0, 720));
        // not draggable: traffic-light cluster (incl. the green dot's x≈87 right
        // edge), the overlay-scrollbar lane, and anything below the header
        assert!(!drag_handle(40.0, 30.0, 900));
        assert!(!drag_handle(86.0, 30.0, 900));
        assert!(!drag_handle(890.0, 40.0, 900));
        assert!(!drag_handle(300.0, 120.0, 900));
        // the first group header (scroller starts at 76) holds a reset button;
        // its clicks must reach the page, not begin_move
        assert!(!drag_handle(300.0, 80.0, 900));
    }

    #[test]
    fn resize_edges_cover_corners_and_sides() {
        assert_eq!(
            resize_edge(2.0, 2.0, 900, 650),
            Some(gdk::SurfaceEdge::NorthWest)
        );
        assert_eq!(
            resize_edge(898.0, 648.0, 900, 650),
            Some(gdk::SurfaceEdge::SouthEast)
        );
        assert_eq!(
            resize_edge(450.0, 649.0, 900, 650),
            Some(gdk::SurfaceEdge::South)
        );
        assert_eq!(resize_edge(450.0, 320.0, 900, 650), None);
    }
}
