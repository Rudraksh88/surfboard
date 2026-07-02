mod apps;
mod bridge;
mod wl;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, Layer, LayerShell};
use wayland_client::Connection;
use wayland_protocols_plasma::plasma_window_management::client::org_kde_plasma_window::OrgKdePlasmaWindow;
use webkit6::prelude::*;
use webkit6::{UserContentManager, WebView};

const APP_ID: &str = "org.dock.svelte";

type ProxyMap = Rc<RefCell<HashMap<String, OrgKdePlasmaWindow>>>;

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().collect();

    // Headless icon-resolution probe: `--resolve <app_id>...`
    if let Some(pos) = args.iter().position(|a| a == "--resolve") {
        let mut r = apps::Resolver::new();
        for id in &args[pos + 1..] {
            let t = wl::Task {
                uuid: String::new(),
                title: String::new(),
                app_id: id.clone(),
                active: false,
                minimized: false,
            };
            let u = r.enrich(&t);
            let icon = u
                .icon
                .as_ref()
                .map(|s| format!("{} B data-uri", s.len()))
                .unwrap_or_else(|| "NONE".into());
            println!("{id} -> name={:?} icon={icon}", u.name);
        }
        return glib::ExitCode::SUCCESS;
    }

    // Headless permission probe: no GTK window, just try to bind the manager.
    if args.iter().any(|a| a == "--check-wm") {
        match wl::check() {
            Ok((ver, count)) => {
                println!("OK: bound org_kde_plasma_window_management v{ver}, {count} windows");
                return glib::ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("FAIL: {e}");
                return glib::ExitCode::FAILURE;
            }
        }
    }

    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_dock);
    app.run()
}

fn build_dock(app: &Application) {
    // shared CSS: transparent windows + the frosted plate tint. Round the plate
    // to better-blur-dx's corner radius so the compositor blur hugs its shape.
    let radius = blur_corner_radius();
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(&format!(
        "window, window.background {{ background-color: transparent; background-image: none; \
         box-shadow: none; border: none; }}\n\
         .plate-bg {{ background-color: rgba(30, 30, 40, 0.55); \
         border: 1px solid rgba(255, 255, 255, 0.08); border-radius: {radius}px; }}"
    ));
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    // --- plate window: the frosted background, blurred by better-blur-dx ---
    // (namespace "svelte-dock-plate" is the class KWin matches on for blur)
    let plate = ApplicationWindow::builder()
        .application(app)
        .default_width(300)
        .default_height(60)
        .build();
    plate.init_layer_shell();
    plate.set_layer(Layer::Top);
    plate.set_anchor(Edge::Bottom, true);
    plate.set_margin(Edge::Bottom, 8);
    plate.set_exclusive_zone(60);
    plate.set_namespace(Some("svelte-dock-plate"));
    let plate_bg = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    plate_bg.add_css_class("plate-bg");
    plate_bg.set_hexpand(true);
    plate_bg.set_vexpand(true);
    plate.set_child(Some(&plate_bg));
    plate.present();

    // --- icon window: transparent webview on the Overlay layer, so it always
    // stacks above the Top-layer plate. Excluded from blur (different class). ---
    let window = ApplicationWindow::builder()
        .application(app)
        .default_height(120)
        .default_width(300)
        .build();
    window.init_layer_shell();
    window.set_layer(Layer::Overlay);
    window.set_anchor(Edge::Bottom, true);
    window.set_margin(Edge::Bottom, 8);
    window.set_exclusive_zone(0); // the plate reserves space, not this
    window.set_namespace(Some("svelte-dock-icons"));

    // --- webview + bridge plumbing ---
    let ucm = UserContentManager::new();
    ucm.register_script_message_handler("dock", None);

    let webview = WebView::builder().user_content_manager(&ucm).build();
    webview.set_background_color(&gdk::RGBA::new(0.0, 0.0, 0.0, 0.0));

    // one Wayland connection, shared: dispatched on the wl thread, requests
    // (activate/close) sent from this thread. None if not on Wayland.
    let conn = Connection::connect_to_env().ok();
    let proxies: ProxyMap = Rc::new(RefCell::new(HashMap::new()));
    let last_json: Rc<RefCell<String>> = Rc::new(RefCell::new("[]".into()));
    let resolver = Rc::new(RefCell::new(apps::Resolver::new()));
    let pins: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(load_pins()));

    // Svelte -> Rust
    {
        let proxies = proxies.clone();
        let last_json = last_json.clone();
        let conn = conn.clone();
        let webview = webview.clone();
        let resolver = resolver.clone();
        let pins = pins.clone();
        let win = window.clone();
        let plate_win = plate.clone();
        ucm.connect_script_message_received(Some("dock"), move |_, value| {
            let raw = value.to_str().to_string();
            let Some(cmd) = bridge::parse(&raw) else {
                return;
            };
            match &cmd {
                bridge::Command::Ready => {
                    push_tasks(&webview, &last_json.borrow());
                    send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                }
                bridge::Command::Layout { w, h, zone } => {
                    // fixed icon window (max zoom); the plate reserves the space
                    win.set_size_request((*w as i32).max(1), (*h as i32).max(1));
                    plate_win.set_exclusive_zone(*zone as i32);
                }
                bridge::Command::Plate { w, h } => {
                    plate_win.set_size_request((*w as i32).max(1), (*h as i32).max(1));
                }
                bridge::Command::Launch { app_id } => launch_app(app_id),
                bridge::Command::Pin { app_id } => {
                    {
                        let mut p = pins.borrow_mut();
                        if !p.iter().any(|x| x == app_id) {
                            p.push(app_id.clone());
                            save_pins(&p);
                        }
                    }
                    send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                }
                bridge::Command::Unpin { app_id } => {
                    {
                        let mut p = pins.borrow_mut();
                        p.retain(|x| x != app_id);
                        save_pins(&p);
                    }
                    send_pins(&webview, &mut resolver.borrow_mut(), &pins.borrow());
                }
                _ => {
                    if let Some(conn) = &conn {
                        bridge::control(&cmd, &proxies.borrow(), conn);
                    }
                }
            }
        });
    }

    // Rust -> Svelte: stream window snapshots from the wl thread
    if let Some(conn) = conn {
        let (tx, rx) = async_channel::unbounded::<wl::Snapshot>();
        wl::spawn(conn, tx);

        let webview = webview.clone();
        glib::spawn_future_local(async move {
            while let Ok(snapshot) = rx.recv().await {
                let mut map = proxies.borrow_mut();
                map.clear();
                let tasks: Vec<apps::UiTask> = snapshot
                    .iter()
                    .map(|(t, p)| {
                        map.insert(t.uuid.clone(), p.clone());
                        resolver.borrow_mut().enrich(t)
                    })
                    .collect();
                drop(map);

                let json = serde_json::to_string(&tasks).unwrap_or_else(|_| "[]".into());
                *last_json.borrow_mut() = json.clone();
                push_tasks(&webview, &json);
            }
        });
    }

    let url = std::env::var("DOCK_URL").unwrap_or_else(|_| "http://localhost:5173".into());
    webview.load_uri(&url);
    window.set_child(Some(&webview));
    window.present();
}

/// Push a task-list JSON array into the frontend.
fn push_tasks(webview: &WebView, json: &str) {
    let script = format!("window.__dock && window.__dock.setTasks({json});");
    webview.evaluate_javascript(&script, None, None, None::<&gio::Cancellable>, |_| {});
}

/// Push the (enriched) pinned-app list into the frontend.
fn send_pins(webview: &WebView, resolver: &mut apps::Resolver, pins: &[String]) {
    let list: Vec<apps::PinInfo> = pins.iter().map(|id| resolver.pin_info(id)).collect();
    let json = serde_json::to_string(&list).unwrap_or_else(|_| "[]".into());
    let script = format!("window.__dock && window.__dock.setPins({json});");
    webview.evaluate_javascript(&script, None, None, None::<&gio::Cancellable>, |_| {});
}

/// Launch an app by desktop id (handles Exec field codes / DBus activation).
fn launch_app(app_id: &str) {
    let desktop_id = format!("{app_id}.desktop");
    match gio::DesktopAppInfo::new(&desktop_id) {
        Some(info) => {
            if let Err(e) = info.launch(&[], None::<&gio::AppLaunchContext>) {
                eprintln!("[launch] {desktop_id}: {e}");
            }
        }
        None => eprintln!("[launch] no desktop entry for {app_id}"),
    }
}

/// better-blur-dx's configured corner radius (kwinrc [Effect-better-blur-dx]),
/// so the plate's rounded rect matches the compositor blur shape. Defaults to
/// the effect's own default (0 = sharp) so they always agree.
fn blur_corner_radius() -> f64 {
    let home = std::env::var("HOME").unwrap_or_default();
    let cfg = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    let text = match std::fs::read_to_string(std::path::PathBuf::from(cfg).join("kwinrc")) {
        Ok(t) => t,
        Err(_) => return 0.0,
    };
    let mut in_group = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_group = l == "[Effect-better-blur-dx]";
        } else if in_group {
            if let Some(v) = l.strip_prefix("CornerRadius=") {
                if let Ok(r) = v.trim().parse::<f64>() {
                    return r;
                }
            }
        }
    }
    0.0
}

fn pins_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let cfg = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    std::path::PathBuf::from(cfg).join("svelte-dock").join("pins.json")
}

fn load_pins() -> Vec<String> {
    std::fs::read_to_string(pins_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_pins(pins: &[String]) {
    let path = pins_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(pins) {
        let _ = std::fs::write(path, json);
    }
}
