//! The dock's frosted background plate — a separate process so it gets its own
//! executable name (= KWin window class "svelte-dock-plate"), which better-blur-dx
//! force-blurs while the icon process ("svelte-dock") is excluded.
//!
//! It draws a translucent rounded box and takes commands on stdin from the main
//! process: "size <w> <h>" and "zone <z>". Exits on stdin EOF (parent gone).

use std::cell::RefCell;
use std::io::BufRead;
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{gdk, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, Layer, LayerShell};

const APP_ID: &str = "org.dock.svelte.plate";
const EDGE_BLEED: i32 = 2;

enum Msg {
    Size(i32, i32),
    Zone(i32),
    Quit,
}

struct SizeAnim {
    current: (f64, f64),
    target: (f64, f64),
    applied: (i32, i32),
}

fn main() -> glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build);
    app.run()
}

fn build(app: &Application) {
    let radius = blur_corner_radius();
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(&format!(
        "window, window.background, window.csd, window.solid-csd {{ \
         background-color: transparent; background-image: none; \
         box-shadow: none; border: none; outline: none; }}\n\
         decoration {{ background: transparent; border: none; box-shadow: none; }}\n\
         .plate-bg {{ \
         background-color: rgba(0, 0, 0, 0.3); \
         box-shadow: inset 0 0 0 1px rgb(0 0 0), inset 0 0 0 2px hsla(0, 0%, 100%, .14);
         border-radius: 10px; }}"
    ));
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let window = ApplicationWindow::builder()
        .application(app)
        .default_width(300 + EDGE_BLEED * 2)
        .default_height(60)
        .build();
    window.init_layer_shell();
    window.set_layer(Layer::Top);
    window.set_anchor(Edge::Bottom, true);
    window.set_margin(Edge::Bottom, 8);
    window.set_exclusive_zone(60);
    window.set_namespace(Some("svelte-dock-plate"));

    let bg = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    bg.add_css_class("plate-bg");
    bg.set_margin_start(EDGE_BLEED);
    bg.set_margin_end(EDGE_BLEED);
    bg.set_hexpand(true);
    bg.set_vexpand(true);
    window.set_child(Some(&bg));
    window.present();

    let size = Rc::new(RefCell::new(SizeAnim {
        current: (300.0, 60.0),
        target: (300.0, 60.0),
        applied: (300, 60),
    }));
    {
        let window = window.clone();
        let size = size.clone();
        glib::timeout_add_local(Duration::from_millis(16), move || {
            const EASE: f64 = 0.42;
            const SNAP: f64 = 0.7;

            let mut s = size.borrow_mut();
            let dx = s.target.0 - s.current.0;
            let dy = s.target.1 - s.current.1;
            if dx.abs() < SNAP && dy.abs() < SNAP {
                s.current = s.target;
            } else {
                s.current.0 += dx * EASE;
                s.current.1 += dy * EASE;
            }

            let next = (s.current.0.round() as i32, s.current.1.round() as i32);
            if next != s.applied {
                window.set_size_request((next.0 + EDGE_BLEED * 2).max(1), next.1.max(1));
                s.applied = next;
            }

            glib::ControlFlow::Continue
        });
    }

    // read commands from stdin on a worker thread -> GTK main loop
    let (tx, rx) = async_channel::unbounded::<Msg>();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            let mut it = line.split_whitespace();
            match it.next() {
                Some("size") => {
                    let w = it.next().and_then(|s| s.parse().ok());
                    let h = it.next().and_then(|s| s.parse().ok());
                    if let (Some(w), Some(h)) = (w, h) {
                        let _ = tx.send_blocking(Msg::Size(w, h));
                    }
                }
                Some("zone") => {
                    if let Some(z) = it.next().and_then(|s| s.parse().ok()) {
                        let _ = tx.send_blocking(Msg::Zone(z));
                    }
                }
                _ => {}
            }
        }
        let _ = tx.send_blocking(Msg::Quit); // parent closed the pipe
    });

    let app = app.clone();
    glib::spawn_future_local(async move {
        let mut current_zone = 60;

        while let Ok(msg) = rx.recv().await {
            match msg {
                Msg::Size(w, h) => {
                    let next = (w.max(1), h.max(1));
                    let mut s = size.borrow_mut();
                    s.target = (next.0 as f64, next.1 as f64);
                }
                Msg::Zone(z) => {
                    if z != current_zone {
                        window.set_exclusive_zone(z);
                        current_zone = z;
                    }
                }
                Msg::Quit => {
                    app.quit();
                    break;
                }
            }
        }
    });
}

/// Match better-blur-dx's corner radius so the plate shape matches the blur.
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
