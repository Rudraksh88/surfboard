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
        .default_height(80)
        .default_width(900)
        .build();

    // --- turn the window into a dock via layer-shell ---
    window.init_layer_shell();
    window.set_layer(Layer::Top);
    // full-width bottom strip; the Svelte pill hugs its content and centres itself
    window.set_anchor(Edge::Bottom, true);
    window.set_anchor(Edge::Left, true);
    window.set_anchor(Edge::Right, true);
    window.set_margin(Edge::Bottom, 8);
    window.auto_exclusive_zone_enable(); // reserve screen space
    window.set_namespace(Some("svelte-dock"));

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

    // Svelte -> Rust
    {
        let proxies = proxies.clone();
        let last_json = last_json.clone();
        let conn = conn.clone();
        let webview = webview.clone();
        ucm.connect_script_message_received(Some("dock"), move |_, value| {
            let raw = value.to_str().to_string();
            let Some(cmd) = bridge::parse(&raw) else {
                return;
            };
            match &cmd {
                bridge::Command::Ready => push_tasks(&webview, &last_json.borrow()),
                bridge::Command::Launch { name } => println!("[bridge] launch {name}"), // M3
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
            let mut resolver = apps::Resolver::new();
            while let Ok(snapshot) = rx.recv().await {
                let mut map = proxies.borrow_mut();
                map.clear();
                let tasks: Vec<apps::UiTask> = snapshot
                    .iter()
                    .map(|(t, p)| {
                        map.insert(t.uuid.clone(), p.clone());
                        resolver.enrich(t)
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
