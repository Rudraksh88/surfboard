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
    let window = ApplicationWindow::builder()
        .application(app)
        .default_height(120)
        .default_width(300)
        .build();

    // --- turn the window into a dock via layer-shell ---
    window.init_layer_shell();
    window.set_layer(Layer::Top);
    // anchor to the bottom edge only; the compositor centres us horizontally.
    // the window is a fixed size big enough for full magnification (see the
    // Layout command handler); it never resizes while hovering, so the dock
    // doesn't shake and windows above it don't reflow. The exclusive zone is
    // set to the *resting* height, so magnified icons overlay windows above.
    window.set_anchor(Edge::Bottom, true);
    window.set_margin(Edge::Bottom, 8);
    window.set_namespace(Some("svelte-dock"));

    // make the GTK window background transparent so only the Svelte pill shows
    // (the WebView alpha otherwise reveals the opaque theme window background)
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(
        "window, window.background { background-color: transparent; background-image: none; \
         box-shadow: none; border: none; }",
    );
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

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
                    win.set_size_request((*w as i32).max(1), (*h as i32).max(1));
                    win.set_exclusive_zone(*zone as i32);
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
