//! The dock's frosted background plate — a separate process so it gets its own
//! executable name (= KWin window class "svelte-dock-plate"), which better-blur-dx
//! force-blurs while the icon process ("svelte-dock") is excluded.
//!
//! It draws a translucent squircle and takes size, zone, and mode commands on
//! stdin from the main process. Exits on stdin EOF (parent gone).

use std::cell::RefCell;
use std::io::BufRead;
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{gdk, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, Layer, LayerShell};

#[path = "svelte_dock_plate/shape.rs"]
mod shape;
#[path = "svelte_dock_plate/wayland_mask.rs"]
mod wayland_mask;

const APP_ID: &str = "org.dock.svelte.plate";
const EDGE_BLEED: i32 = 0;
const DEFAULT_WINDOW_MARGIN_BOTTOM: i32 = 8;
const UNMAPPED_SIZE: i32 = 1;
const STARTUP_PLATE_Y_OFFSET: i32 = 24;

enum Msg {
    Size(i32, i32),
    Zone(i32),
    /// Dock float mode (ZPR-9): true = docked (flush, bottom pushed off-screen).
    Mode(bool),
    Margin(i32),
    Shape(shape::Shape),
    Style(PlateStyle),
    Quit,
}

#[derive(Clone, Copy)]
struct PlateStyle {
    red: f64,
    green: f64,
    blue: f64,
    opacity: f64,
}

impl Default for PlateStyle {
    fn default() -> Self {
        Self {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            opacity: 0.3,
        }
    }
}

impl PlateStyle {
    fn normalized(mut self) -> Self {
        self.red = self.red.clamp(0.0, 1.0);
        self.green = self.green.clamp(0.0, 1.0);
        self.blue = self.blue.clamp(0.0, 1.0);
        self.opacity = self.opacity.clamp(0.0, 1.0);
        self
    }
}

struct PlateMask {
    gdk_surface: gdk::Surface,
    effect: wayland_mask::SurfaceEffect,
}

impl PlateMask {
    fn new(window: &ApplicationWindow) -> Option<Self> {
        Some(Self {
            gdk_surface: window.surface()?,
            effect: wayland_mask::SurfaceEffect::new(window)?,
        })
    }

    fn apply(&self, spans: &[wayland_mask::SpanRect]) {
        let rectangles: Vec<_> = spans
            .iter()
            .map(|r| gtk4::cairo::RectangleInt::new(r.x, r.y, r.width, r.height))
            .collect();
        self.gdk_surface
            .set_input_region(&gtk4::cairo::Region::create_rectangles(&rectangles));
        self.effect.apply(spans);
    }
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

fn shape_radius_px(shape: &shape::Shape) -> i32 {
    shape.radius.round().max(0.0) as i32
}

fn resting_margin(docked: bool, shape: &shape::Shape, floating_margin: i32) -> i32 {
    if docked {
        -shape_radius_px(shape)
    } else {
        floating_margin
    }
}

fn applied_height(height: i32, docked: bool, shape: &shape::Shape) -> i32 {
    height + if docked { shape_radius_px(shape) } else { 0 }
}

fn applied_zone(zone: i32, docked: bool, shape: &shape::Shape, floating_margin: i32) -> i32 {
    zone + floating_margin - resting_margin(docked, shape, floating_margin)
}

fn main() -> glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build);
    app.run()
}

fn build(app: &Application) {
    let plate_shape = Rc::new(RefCell::new(shape::Shape::default()));
    let plate_style = Rc::new(RefCell::new(PlateStyle::default()));
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(
        "window, window.background, window.csd, window.solid-csd { \
         background-color: transparent; background-image: none; \
         box-shadow: none; border: none; outline: none; }\n\
         decoration { background: transparent; border: none; box-shadow: none; }",
    );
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
        .default_height(UNMAPPED_SIZE)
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
    window.set_margin(
        Edge::Bottom,
        DEFAULT_WINDOW_MARGIN_BOTTOM - STARTUP_PLATE_Y_OFFSET,
    );
    window.set_exclusive_zone(60);
    window.set_namespace(Some("svelte-dock-plate"));

    let plate_canvas = gtk4::DrawingArea::new();
    plate_canvas.set_hexpand(true);
    plate_canvas.set_vexpand(true);
    {
        let plate_shape = plate_shape.clone();
        let plate_style = plate_style.clone();
        plate_canvas.set_draw_func(move |_, cr, width, height| {
            cr.set_antialias(gtk4::cairo::Antialias::Best);
            let shape = plate_shape.borrow();
            let style = plate_style.borrow();

            shape::append_path(cr, width as f64, height as f64, 0.5, &shape);
            cr.set_source_rgba(style.red, style.green, style.blue, style.opacity);
            let _ = cr.fill_preserve();
            cr.set_source_rgb(
                0x12 as f64 / 255.0,
                0x12 as f64 / 255.0,
                0x12 as f64 / 255.0,
            );
            cr.set_line_width(1.0);
            let _ = cr.stroke();

            shape::append_path(cr, width as f64, height as f64, 1.5, &shape);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.2);
            cr.set_line_width(1.0);
            let _ = cr.stroke();
        });
    }
    window.set_child(Some(&plate_canvas));
    // gtk-layer-shell assigns the surface role while mapping. Do not request
    // the GDK/Wayland surface before present(), or GTK realizes a toplevel.
    let plate_mask = Rc::new(RefCell::new(None::<PlateMask>));

    let size = Rc::new(RefCell::new(SizeAnim {
        current: (1.0, UNMAPPED_SIZE as f64),
        target: (1.0, UNMAPPED_SIZE as f64),
        applied: (1, UNMAPPED_SIZE),
        bottom_current: (DEFAULT_WINDOW_MARGIN_BOTTOM - STARTUP_PLATE_Y_OFFSET) as f64,
        bottom_target: (DEFAULT_WINDOW_MARGIN_BOTTOM - STARTUP_PLATE_Y_OFFSET) as f64,
        bottom_applied: DEFAULT_WINDOW_MARGIN_BOTTOM - STARTUP_PLATE_Y_OFFSET,
        startup_slide_started: false,
    }));
    {
        let window = window.clone();
        let plate_canvas = plate_canvas.clone();
        let plate_mask = plate_mask.clone();
        let size = size.clone();
        let plate_shape = plate_shape.clone();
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
                    mask.apply(&shape::region_spans(
                        next.0 + EDGE_BLEED * 2,
                        next.1,
                        &plate_shape.borrow(),
                    ));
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
                Some("margin") => {
                    if let Some(margin) = it.next().and_then(|s| s.parse().ok()) {
                        let _ = tx.send_blocking(Msg::Margin(margin));
                    }
                }
                Some("shape") => {
                    let radius = it.next().and_then(|s| s.parse().ok());
                    let k = it.next().and_then(|s| s.parse().ok());
                    if let (Some(radius), Some(k)) = (radius, k) {
                        let _ =
                            tx.send_blocking(Msg::Shape(shape::Shape { radius, k }.normalized()));
                    }
                }
                Some("style") => {
                    let red = it.next().and_then(|s| s.parse().ok());
                    let green = it.next().and_then(|s| s.parse().ok());
                    let blue = it.next().and_then(|s| s.parse().ok());
                    let opacity = it.next().and_then(|s| s.parse().ok());
                    if let (Some(red), Some(green), Some(blue), Some(opacity)) =
                        (red, green, blue, opacity)
                    {
                        let _ = tx.send_blocking(Msg::Style(
                            PlateStyle {
                                red,
                                green,
                                blue,
                                opacity,
                            }
                            .normalized(),
                        ));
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
        // ZPR-9 float mode. In docked mode the plate is grown by its corner radius
        // and its margin set negative so the rounded bottom corners fall below the
        // screen edge (flush bottom, rounded top). `last_h` is the frontend's logical
        // plate height, so a mode flip can recompute the applied height.
        let mut docked = false;
        let mut floating_margin = DEFAULT_WINDOW_MARGIN_BOTTOM;
        let mut last_h = UNMAPPED_SIZE;
        // KWin's reserved strut (and where it pushes the zero-zone tooltip surface above
        // the plate) is `exclusive_zone + bottom_margin`. Docked mode's negative margin
        // (-r, the off-screen-corner trick) would shrink both by r — letting windows
        // overlap the plate and dragging the tooltip r lower. Add the margin's deviation
        // from the normal +MARGIN_BOTTOM back into the exclusive zone so the effective
        // boundary stays `raw zone + floating margin` in both modes. The frontend offsets
        // that margin when zero top clearance should sit flush with the plate. ZPR-9.
        while let Ok(msg) = rx.recv().await {
            match msg {
                Msg::Size(w, h) => {
                    last_h = h.max(1);
                    let next = (
                        w.max(1),
                        applied_height(last_h, docked, &plate_shape.borrow()),
                    );
                    if !plate_presented {
                        let start_margin =
                            resting_margin(docked, &plate_shape.borrow(), floating_margin)
                                - STARTUP_PLATE_Y_OFFSET;
                        {
                            let mut s = size.borrow_mut();
                            s.current = (next.0 as f64, next.1 as f64);
                            s.target = s.current;
                            s.applied = next;
                            s.bottom_current = start_margin as f64;
                            s.bottom_target =
                                resting_margin(docked, &plate_shape.borrow(), floating_margin)
                                    as f64;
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
                        let initial_spans = shape::region_spans(
                            next.0 + EDGE_BLEED * 2,
                            next.1,
                            &plate_shape.borrow(),
                        );
                        window.add_tick_callback(move |window, _| {
                            if let Some(mask) = PlateMask::new(window) {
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
                    window.set_exclusive_zone(applied_zone(
                        z,
                        docked,
                        &plate_shape.borrow(),
                        floating_margin,
                    ));
                }
                Msg::Mode(d) => {
                    docked = d;
                    // the compensation depends on the (now-changed) margin, so reapply
                    window.set_exclusive_zone(applied_zone(
                        current_zone,
                        docked,
                        &plate_shape.borrow(),
                        floating_margin,
                    ));
                    if plate_presented {
                        // Snap (don't ease) so the plate stays aligned with the icon
                        // row, which repositions instantly on the frontend. The extra
                        // `r` of height in docked mode lives below the screen edge, so
                        // the visible height is unchanged — only the top edge shifts.
                        let mut s = size.borrow_mut();
                        s.target.1 = applied_height(last_h, docked, &plate_shape.borrow()) as f64;
                        s.current.1 = s.target.1;
                        s.bottom_target =
                            resting_margin(docked, &plate_shape.borrow(), floating_margin) as f64;
                        s.bottom_current = s.bottom_target;
                    }
                }
                Msg::Margin(margin) => {
                    floating_margin = margin.clamp(0, 48);
                    window.set_exclusive_zone(applied_zone(
                        current_zone,
                        docked,
                        &plate_shape.borrow(),
                        floating_margin,
                    ));
                    if plate_presented {
                        let next_margin =
                            resting_margin(docked, &plate_shape.borrow(), floating_margin) as f64;
                        let mut s = size.borrow_mut();
                        // The icon row moves on the same canonical update. Snap the
                        // native glass with it so the two surfaces never drift.
                        s.bottom_target = next_margin;
                        s.bottom_current = next_margin;
                    }
                }
                Msg::Shape(next_shape) => {
                    *plate_shape.borrow_mut() = next_shape;
                    window.set_exclusive_zone(applied_zone(
                        current_zone,
                        docked,
                        &plate_shape.borrow(),
                        floating_margin,
                    ));
                    if plate_presented {
                        let next_height =
                            applied_height(last_h, docked, &plate_shape.borrow()) as f64;
                        let next_margin =
                            resting_margin(docked, &plate_shape.borrow(), floating_margin) as f64;
                        let mut s = size.borrow_mut();
                        s.target.1 = next_height;
                        s.current.1 = next_height;
                        s.bottom_target = next_margin;
                        s.bottom_current = next_margin;
                        if let Some(mask) = plate_mask.borrow().as_ref() {
                            mask.apply(&shape::region_spans(
                                s.applied.0 + EDGE_BLEED * 2,
                                next_height.round() as i32,
                                &plate_shape.borrow(),
                            ));
                        }
                    }
                    plate_canvas.queue_draw();
                }
                Msg::Style(next_style) => {
                    *plate_style.borrow_mut() = next_style;
                    plate_canvas.queue_draw();
                }
                Msg::Quit => {
                    app.quit();
                    break;
                }
            }
        }
    });
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn floating_margin_and_docked_compensation_share_one_runtime_value() {
        let shape = shape::Shape::default();
        assert_eq!(resting_margin(false, &shape, 18), 18);
        assert_eq!(applied_zone(100, false, &shape, 18), 100);
        assert_eq!(resting_margin(true, &shape, 18), -28);
        assert_eq!(applied_zone(100, true, &shape, 18), 146);
    }
}
