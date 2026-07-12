//! Native tooltip surface for the dock. It is a separate process so KWin and
//! Better Blur DX can identify and configure it independently from the plate.

use std::io::BufRead;
use std::time::Duration;

use base64::prelude::*;
use gtk4::prelude::*;
use gtk4::{gdk, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, Layer, LayerShell};

const APP_ID: &str = "org.dock.svelte.tooltip";
const TOOLTIP_PAD_X: i32 = 10;
const TOOLTIP_PAD_Y: i32 = 4;
const TOOLTIP_OUTLINE_GAP: i32 = 0;
const TOOLTIP_RADIUS: f64 = 7.0;

enum Msg {
    Zone(i32),
    Tooltip {
        visible: bool,
        cx: i32,
        w: i32,
        h: i32,
        bottom: i32,
        name: String,
    },
    Quit,
}

fn main() -> glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build);
    app.run()
}

fn build(app: &Application) {
    let inner_radius = (TOOLTIP_RADIUS - 1.0 - TOOLTIP_OUTLINE_GAP as f64).max(0.0);
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(&format!(
        "window, window.background, window.csd, window.solid-csd {{ \
         background-color: transparent; background-image: none; \
         box-shadow: none; border: none; outline: none; }}\n\
         decoration {{ background: transparent; border: none; box-shadow: none; }}\n\
         .tooltip-frame {{ \
         background-color: transparent; \
         border: 1px solid #121212; \
         border-radius: {TOOLTIP_RADIUS}px; }}\n\
         .tooltip-bg {{ \
         background-color: rgba(5, 5, 5, 0.5); \
         border: 1px solid rgba(255, 255, 255, 0.2); \
         border-radius: {inner_radius}px; }}\n\
         .tooltip-label {{ \
         color: rgba(255, 255, 255, 0.85); \
         font-family: system-ui, sans-serif; \
         font-variation-settings: 'opsz' 19; \
         font-size: 14px; \
         letter-spacing: -0.2px; \
         font-weight: 660; }}"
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
        .default_width(1)
        .default_height(1)
        .build();
    window.init_layer_shell();
    window.set_layer(Layer::Top);
    window.set_anchor(Edge::Left, true);
    window.set_anchor(Edge::Bottom, true);
    window.set_exclusive_zone(0);
    window.set_namespace(Some("svelte-dock-tooltip"));

    let frame = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    frame.add_css_class("tooltip-frame");
    frame.set_halign(gtk4::Align::Center);
    frame.set_valign(gtk4::Align::Center);
    frame.set_hexpand(true);
    frame.set_vexpand(true);

    let background = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    background.add_css_class("tooltip-bg");
    background.set_halign(gtk4::Align::Center);
    background.set_valign(gtk4::Align::Center);
    background.set_hexpand(true);
    background.set_vexpand(true);
    background.set_margin_start(TOOLTIP_OUTLINE_GAP);
    background.set_margin_end(TOOLTIP_OUTLINE_GAP);
    background.set_margin_top(TOOLTIP_OUTLINE_GAP);
    background.set_margin_bottom(TOOLTIP_OUTLINE_GAP);

    let label = gtk4::Label::new(None);
    label.add_css_class("tooltip-label");
    label.set_margin_start(TOOLTIP_PAD_X);
    label.set_margin_end(TOOLTIP_PAD_X);
    label.set_margin_top(TOOLTIP_PAD_Y);
    label.set_margin_bottom(TOOLTIP_PAD_Y);
    label.set_xalign(0.5);
    label.set_single_line_mode(true);
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    label.set_halign(gtk4::Align::Center);
    label.set_valign(gtk4::Align::Center);
    label.set_hexpand(true);
    background.append(&label);
    frame.append(&background);
    window.set_child(Some(&frame));

    // Keep one mapped surface and park it offscreen when hidden. Remapping made
    // the compositor briefly reuse stale blur content at tooltip boundaries.
    window.set_margin(Edge::Left, monitor_width() + 64);
    window.set_margin(Edge::Bottom, 0);
    window.present();

    let (tx, rx) = async_channel::unbounded::<Msg>();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            let mut it = line.split_whitespace();
            match it.next() {
                Some("zone") => {
                    if let Some(zone) = it.next().and_then(|value| value.parse().ok()) {
                        let _ = tx.send_blocking(Msg::Zone(zone));
                    }
                }
                Some("tooltip") => {
                    let visible = it.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0) != 0;
                    let cx = it.next().and_then(|s| s.parse().ok());
                    let w = it.next().and_then(|s| s.parse().ok());
                    let h = it.next().and_then(|s| s.parse().ok());
                    let bottom = it.next().and_then(|s| s.parse().ok());
                    let name = it
                        .next()
                        .and_then(|s| BASE64_STANDARD.decode(s).ok())
                        .and_then(|bytes| String::from_utf8(bytes).ok())
                        .unwrap_or_default();
                    if let (Some(cx), Some(w), Some(h), Some(bottom)) = (cx, w, h, bottom) {
                        let _ = tx.send_blocking(Msg::Tooltip {
                            visible,
                            cx,
                            w,
                            h,
                            bottom,
                            name,
                        });
                    }
                }
                _ => {}
            }
        }
        let _ = tx.send_blocking(Msg::Quit);
    });

    let app = app.clone();
    glib::spawn_future_local(async move {
        let mut current_zone = 60;
        while let Ok(msg) = rx.recv().await {
            match msg {
                Msg::Zone(zone) => current_zone = zone,
                Msg::Tooltip {
                    visible,
                    cx,
                    w,
                    h,
                    bottom,
                    name,
                } => {
                    if !visible {
                        window.set_margin(Edge::Left, monitor_width() + 64);
                        continue;
                    }

                    let w = w.max(1);
                    let h = h.max(1);
                    let inner_w = (w - TOOLTIP_OUTLINE_GAP * 2).max(1);
                    let inner_h = (h - TOOLTIP_OUTLINE_GAP * 2).max(1);
                    label.set_label(&name);
                    frame.set_size_request(w, h);
                    background.set_size_request(inner_w, inner_h);
                    label.set_size_request(
                        (inner_w - TOOLTIP_PAD_X * 2).max(1),
                        (inner_h - TOOLTIP_PAD_Y * 2).max(1),
                    );
                    window.set_size_request(w, h);
                    window.set_margin(Edge::Left, (monitor_width() / 2 + cx - w / 2).max(0));
                    window.set_margin(Edge::Bottom, (bottom - current_zone).max(0));

                    for delay in [16u64, 48, 100, 180, 320] {
                        let window = window.clone();
                        glib::timeout_add_local_once(Duration::from_millis(delay), move || {
                            window.queue_draw();
                        });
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

fn monitor_width() -> i32 {
    gdk::Display::default()
        .and_then(|display| display.monitors().item(0))
        .and_then(|obj| obj.downcast::<gdk::Monitor>().ok())
        .map(|monitor| monitor.geometry().width())
        .unwrap_or(1920)
}
