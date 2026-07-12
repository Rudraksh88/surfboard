//! The dock's frosted background plate — a separate process so it gets its own
//! executable name (= KWin window class "svelte-dock-plate"), which better-blur-dx
//! force-blurs while the icon process ("svelte-dock") is excluded.
//!
//! It draws a translucent squircle and takes commands on stdin from the main
//! process: "size <w> <h>", "zone <z>", and "tooltip ...". Exits on stdin EOF
//! (parent gone).

use std::cell::RefCell;
use std::io::BufRead;
use std::rc::Rc;
use std::time::Duration;

use base64::prelude::*;
use gtk4::prelude::*;
use gtk4::{gdk, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, Layer, LayerShell};

#[path = "svelte_dock_plate/shape.rs"]
mod shape;
#[path = "svelte_dock_plate/wayland_mask.rs"]
mod wayland_mask;

const APP_ID: &str = "org.dock.svelte.plate";
const EDGE_BLEED: i32 = 0;
const WINDOW_MARGIN_BOTTOM: i32 = 8;
// Matches the frontend's resting plate height (BASE + PAD_TOP + PAD_BOTTOM). The frontend
// still owns the authoritative size; this only avoids a short 60px-tall first
// paint before the first "size" command arrives.
const INITIAL_PLATE_H: i32 = 82;
const STARTUP_PLATE_Y_OFFSET: i32 = 24;
const TOOLTIP_PAD_X: i32 = 10;
const TOOLTIP_PAD_Y: i32 = 4;
const TOOLTIP_OUTLINE_GAP: i32 = 0;
// The tooltip shares the plate's executable name, so better-blur-dx blurs it at
// the plate's corner radius (kwinrc CornerRadius / WindowOverrides = 10). Keep
// the tint radius <= that so the blur never pokes past the visible chip corners.
const TOOLTIP_RADIUS: f64 = 7.0;

enum Msg {
    Size(i32, i32),
    Zone(i32),
    /// Dock float mode (ZPR-9): true = docked (flush, bottom pushed off-screen).
    Mode(bool),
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

struct SizeAnim {
    current: (f64, f64),
    target: (f64, f64),
    applied: (i32, i32),
    bottom_current: f64,
    bottom_target: f64,
    bottom_applied: i32,
    startup_slide_started: bool,
}

fn main() -> glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build);
    app.run()
}

fn build(app: &Application) {
    let radius = shape::RADIUS;
    let tip_radius = TOOLTIP_RADIUS;
    let inner_tip_radius = (tip_radius - 1.0 - TOOLTIP_OUTLINE_GAP as f64).max(0.0);
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(&format!(
        "window, window.background, window.csd, window.solid-csd {{ \
         background-color: transparent; background-image: none; \
         box-shadow: none; border: none; outline: none; }}\n\
         decoration {{ background: transparent; border: none; box-shadow: none; }}\n\
         .tooltip-frame {{ \
         background-color: transparent; \
         border: 1px solid #121212; \
         border-radius: {tip_radius}px; }}\n\
         .tooltip-bg {{ \
         background-color: rgba(5, 5, 5, 0.5); \
         border: 1px solid rgba(255, 255, 255, 0.2); \
         border-radius: {inner_tip_radius}px; }}\n\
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
        .default_width(1 + EDGE_BLEED * 2)
        .default_height(INITIAL_PLATE_H)
        .build();
    window.init_layer_shell();
    // Top layer: KWin stacks fullscreen windows above Top but below Overlay, so a
    // Top-layer dock is covered by fullscreen apps — the desired default (the dock
    // shouldn't hover over fullscreen; it behaves like a stock Plasma panel, ZPR-25).
    // The icon window shares this Top layer; KWin stacks same-layer surfaces by map
    // order, so the icons re-assert themselves above this plate via a readiness
    // handshake (see main.rs).
    window.set_layer(Layer::Top);
    window.set_anchor(Edge::Bottom, true);
    window.set_margin(Edge::Bottom, WINDOW_MARGIN_BOTTOM - STARTUP_PLATE_Y_OFFSET);
    window.set_exclusive_zone(60);
    window.set_namespace(Some("svelte-dock-plate"));

    let plate_canvas = gtk4::DrawingArea::new();
    plate_canvas.set_hexpand(true);
    plate_canvas.set_vexpand(true);
    plate_canvas.set_draw_func(|_, cr, width, height| {
        cr.set_antialias(gtk4::cairo::Antialias::Best);

        shape::append_path(cr, width as f64, height as f64, 0.5);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.3);
        let _ = cr.fill_preserve();
        cr.set_source_rgb(
            0x12 as f64 / 255.0,
            0x12 as f64 / 255.0,
            0x12 as f64 / 255.0,
        );
        cr.set_line_width(1.0);
        let _ = cr.stroke();

        shape::append_path(cr, width as f64, height as f64, 1.5);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.2);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
    });
    window.set_child(Some(&plate_canvas));
    // gtk-layer-shell assigns the surface role while mapping. Do not request
    // the GDK/Wayland surface before present(), or GTK realizes a toplevel.
    let plate_mask = Rc::new(RefCell::new(None::<wayland_mask::PlateMask>));

    let tooltip_window = ApplicationWindow::builder()
        .application(app)
        .default_width(1)
        .default_height(1)
        .build();
    tooltip_window.init_layer_shell();
    // Top, same layer as the plate (tooltips only show on hover, never under a
    // fullscreen app anyway).
    tooltip_window.set_layer(Layer::Top);
    tooltip_window.set_anchor(Edge::Left, true);
    tooltip_window.set_anchor(Edge::Bottom, true);
    tooltip_window.set_exclusive_zone(0);
    tooltip_window.set_namespace(Some("svelte-dock-tooltip"));

    let tooltip_frame = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    tooltip_frame.add_css_class("tooltip-frame");
    tooltip_frame.set_halign(gtk4::Align::Center);
    tooltip_frame.set_valign(gtk4::Align::Center);
    tooltip_frame.set_hexpand(true);
    tooltip_frame.set_vexpand(true);
    tooltip_frame.set_visible(false);

    let tooltip_bg = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    tooltip_bg.add_css_class("tooltip-bg");
    tooltip_bg.set_halign(gtk4::Align::Center);
    tooltip_bg.set_valign(gtk4::Align::Center);
    tooltip_bg.set_hexpand(true);
    tooltip_bg.set_vexpand(true);
    tooltip_bg.set_margin_start(TOOLTIP_OUTLINE_GAP);
    tooltip_bg.set_margin_end(TOOLTIP_OUTLINE_GAP);
    tooltip_bg.set_margin_top(TOOLTIP_OUTLINE_GAP);
    tooltip_bg.set_margin_bottom(TOOLTIP_OUTLINE_GAP);

    let tooltip_label = gtk4::Label::new(None);
    tooltip_label.add_css_class("tooltip-label");
    tooltip_label.set_margin_start(TOOLTIP_PAD_X);
    tooltip_label.set_margin_end(TOOLTIP_PAD_X);
    tooltip_label.set_margin_top(TOOLTIP_PAD_Y);
    tooltip_label.set_margin_bottom(TOOLTIP_PAD_Y);
    tooltip_label.set_xalign(0.5);
    tooltip_label.set_single_line_mode(true);
    tooltip_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    tooltip_label.set_halign(gtk4::Align::Center);
    tooltip_label.set_valign(gtk4::Align::Center);
    tooltip_label.set_hexpand(true);
    tooltip_bg.append(&tooltip_label);
    tooltip_frame.append(&tooltip_bg);
    tooltip_window.set_child(Some(&tooltip_frame));

    // Map the tooltip ONCE, parked offscreen. We never hide()/present() it again:
    // the unmap->map churn is what makes better-blur-dx flash a stale/cached blur
    // on entry/exit. "Hiding" is just parking it off the right edge — a plain move
    // of a mapped window, which the compositor blurs cleanly.
    tooltip_frame.set_visible(true);
    let park_x = monitor_width() + 64;
    tooltip_window.set_margin(Edge::Left, park_x);
    tooltip_window.set_margin(Edge::Bottom, 0);
    tooltip_window.present();

    let size = Rc::new(RefCell::new(SizeAnim {
        current: (1.0, INITIAL_PLATE_H as f64),
        target: (1.0, INITIAL_PLATE_H as f64),
        applied: (1, INITIAL_PLATE_H),
        bottom_current: (WINDOW_MARGIN_BOTTOM - STARTUP_PLATE_Y_OFFSET) as f64,
        bottom_target: (WINDOW_MARGIN_BOTTOM - STARTUP_PLATE_Y_OFFSET) as f64,
        bottom_applied: WINDOW_MARGIN_BOTTOM - STARTUP_PLATE_Y_OFFSET,
        startup_slide_started: false,
    }));
    {
        let window = window.clone();
        let plate_canvas = plate_canvas.clone();
        let plate_mask = plate_mask.clone();
        let size = size.clone();
        glib::timeout_add_local(Duration::from_millis(16), move || {
            const EASE: f64 = 0.42;
            const Y_EASE: f64 = 0.22;
            const SNAP: f64 = 0.7;

            let mut s = size.borrow_mut();
            let dx = s.target.0 - s.current.0;
            if dx.abs() < SNAP {
                s.current.0 = s.target.0;
            } else {
                s.current.0 += dx * EASE;
            }
            // Height changes are rare and visually read as a plate pop; keep
            // resize animation horizontal so startup is a clean width reveal.
            s.current.1 = s.target.1;
            let dy = s.bottom_target - s.bottom_current;
            if dy.abs() < SNAP {
                s.bottom_current = s.bottom_target;
            } else {
                s.bottom_current += dy * Y_EASE;
            }

            let next = (s.current.0.round() as i32, s.current.1.round() as i32);
            if next != s.applied {
                window.set_size_request((next.0 + EDGE_BLEED * 2).max(1), next.1.max(1));
                plate_canvas.queue_draw();
                if let Some(mask) = plate_mask.borrow().as_ref() {
                    mask.apply(&shape::region_spans(next.0 + EDGE_BLEED * 2, next.1));
                }
                s.applied = next;
            }
            let next_bottom = s.bottom_current.round() as i32;
            if next_bottom != s.bottom_applied {
                window.set_margin(Edge::Bottom, next_bottom);
                s.bottom_applied = next_bottom;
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
                Some("mode") => {
                    let _ = tx.send_blocking(Msg::Mode(it.next() == Some("docked")));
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
        let _ = tx.send_blocking(Msg::Quit); // parent closed the pipe
    });

    let app = app.clone();
    glib::spawn_future_local(async move {
        let mut current_zone = 60;
        let mut plate_presented = false;
        // ZPR-9 float mode. `r` = corner radius: in docked mode the plate is grown by
        // `r` and its margin set to `-r` so the rounded bottom corners fall below the
        // screen edge (flush bottom, rounded top). `last_h` is the frontend's logical
        // plate height, so a mode flip can recompute the applied height.
        let r = radius.round().max(0.0) as i32;
        let mut docked = false;
        let mut last_h = INITIAL_PLATE_H;
        let resting_margin = |docked: bool| if docked { -r } else { WINDOW_MARGIN_BOTTOM };
        let applied_h = |h: i32, docked: bool| h + if docked { r } else { 0 };
        // KWin's reserved strut (and where it pushes the zero-zone tooltip surface above
        // the plate) is `exclusive_zone + bottom_margin`. Docked mode's negative margin
        // (-r, the off-screen-corner trick) would shrink both by r — letting windows
        // overlap the plate and dragging the tooltip r lower. Add the margin's deviation
        // from the normal +MARGIN_BOTTOM back into the exclusive zone so the strut lands
        // at the plate's visible top + the same gap in both modes (floating: +0). ZPR-9.
        let zone_comp = |docked: bool| WINDOW_MARGIN_BOTTOM - resting_margin(docked);
        let applied_zone = move |z: i32, docked: bool| z + zone_comp(docked);

        while let Ok(msg) = rx.recv().await {
            match msg {
                Msg::Size(w, h) => {
                    last_h = h.max(1);
                    let next = (w.max(1), applied_h(last_h, docked));
                    if !plate_presented {
                        let start_margin = resting_margin(docked) - STARTUP_PLATE_Y_OFFSET;
                        {
                            let mut s = size.borrow_mut();
                            s.current = (next.0 as f64, next.1 as f64);
                            s.target = s.current;
                            s.applied = next;
                            s.bottom_current = start_margin as f64;
                            s.bottom_target = resting_margin(docked) as f64;
                            s.bottom_applied = start_margin;
                            s.startup_slide_started = true;
                        }
                        window.set_size_request((next.0 + EDGE_BLEED * 2).max(1), next.1.max(1));
                        plate_canvas.queue_draw();
                        window.set_margin(Edge::Bottom, start_margin);
                        window.present();
                        plate_presented = true;
                        // Tell the host our surface is up so it can re-raise
                        // the icon window above us (ZPR-25). Emit on the first frame
                        // (not right after present) so KWin has really committed the
                        // surface first — otherwise the re-raise could race us.
                        let plate_mask = plate_mask.clone();
                        let initial_spans = shape::region_spans(next.0 + EDGE_BLEED * 2, next.1);
                        window.add_tick_callback(move |window, _| {
                            if let Some(mask) = wayland_mask::PlateMask::new(window) {
                                mask.apply(&initial_spans);
                                *plate_mask.borrow_mut() = Some(mask);
                                // ext_background_effect_v1 applies on the next
                                // wl_surface commit; let GTK own that commit.
                                window.queue_draw();
                            }
                            use std::io::Write;
                            let mut out = std::io::stdout().lock();
                            let _ = writeln!(out, "PLATE_MAPPED");
                            let _ = out.flush();
                            glib::ControlFlow::Break
                        });
                    } else {
                        let mut s = size.borrow_mut();
                        s.target = (next.0 as f64, next.1 as f64);
                    }
                }
                Msg::Zone(z) => {
                    // keep current_zone as the RAW frontend value (the tooltip's
                    // placement subtracts it); apply the margin-compensated zone.
                    current_zone = z;
                    window.set_exclusive_zone(applied_zone(z, docked));
                }
                Msg::Mode(d) => {
                    docked = d;
                    // the compensation depends on the (now-changed) margin, so reapply
                    window.set_exclusive_zone(applied_zone(current_zone, docked));
                    if plate_presented {
                        // Snap (don't ease) so the plate stays aligned with the icon
                        // row, which repositions instantly on the frontend. The extra
                        // `r` of height in docked mode lives below the screen edge, so
                        // the visible height is unchanged — only the top edge shifts.
                        let mut s = size.borrow_mut();
                        s.target.1 = applied_h(last_h, docked) as f64;
                        s.current.1 = s.target.1;
                        s.bottom_target = resting_margin(docked) as f64;
                        s.bottom_current = s.bottom_target;
                    }
                }
                Msg::Tooltip {
                    visible,
                    cx,
                    w,
                    h,
                    bottom,
                    name,
                } => {
                    if !visible {
                        // stay mapped; park off the right edge (no unmap flash)
                        tooltip_window.set_margin(Edge::Left, monitor_width() + 64);
                        continue;
                    }

                    let w = w.max(1);
                    let h = h.max(1);
                    let inner_w = (w - TOOLTIP_OUTLINE_GAP * 2).max(1);
                    let inner_h = (h - TOOLTIP_OUTLINE_GAP * 2).max(1);
                    tooltip_label.set_label(&name);
                    tooltip_frame.set_size_request(w, h);
                    tooltip_bg.set_size_request(inner_w, inner_h);
                    tooltip_label.set_size_request(
                        (inner_w - TOOLTIP_PAD_X * 2).max(1),
                        (inner_h - TOOLTIP_PAD_Y * 2).max(1),
                    );
                    let left = monitor_width() / 2 + cx - w / 2;
                    let bottom = bottom - current_zone;
                    tooltip_window.set_size_request(w, h);
                    tooltip_window.set_margin(Edge::Left, left.max(0));
                    tooltip_window.set_margin(Edge::Bottom, bottom.max(0));
                    // A freshly-repositioned translucent surface can show a
                    // stale/edge-artifacted blur on its first frame — it clears on
                    // the next damage, which is why nudging the mouse fixes it.
                    // Force follow-up frames so better-blur-dx settles immediately.
                    // The nudges run long enough (>300ms) to outlast a plate
                    // resize-ease still re-blurring behind a just-arrived icon,
                    // which otherwise leaves the tooltip artifacted until hover.
                    for delay in [16u64, 48, 100, 180, 320] {
                        let tw = tooltip_window.clone();
                        glib::timeout_add_local_once(Duration::from_millis(delay), move || {
                            tw.queue_draw();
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
