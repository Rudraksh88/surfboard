use gtk4::prelude::*;
use gtk4::{gdk, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, Layer, LayerShell};
use webkit6::prelude::*;
use webkit6::{UserContentManager, WebView};

const APP_ID: &str = "org.dock.svelte";

fn main() -> glib::ExitCode {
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
    window.set_anchor(Edge::Bottom, true);
    window.set_margin(Edge::Bottom, 8);
    window.auto_exclusive_zone_enable(); // reserve screen space
    window.set_namespace(Some("svelte-dock"));

    // --- JS -> Rust bridge: window.webkit.messageHandlers.dock.postMessage(...) ---
    let ucm = UserContentManager::new();
    ucm.register_script_message_handler("dock", None);
    ucm.connect_script_message_received(Some("dock"), |_ucm, value| {
        println!("[dock] from svelte: {}", value.to_str());
    });

    let webview = WebView::builder().user_content_manager(&ucm).build();
    // transparent bg so the Svelte CSS fully controls the look
    webview.set_background_color(&gdk::RGBA::new(0.0, 0.0, 0.0, 0.0));

    // dev: vite server. prod: swap for an embedded custom-scheme URI later.
    let url = std::env::var("DOCK_URL").unwrap_or_else(|_| "http://localhost:5173".into());
    webview.load_uri(&url);

    window.set_child(Some(&webview));
    window.present();
}
