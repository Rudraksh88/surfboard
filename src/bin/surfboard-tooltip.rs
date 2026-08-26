//! Native tooltip surface for the dock. It is a separate process so KWin and
//! Better Blur DX can identify and configure it independently from the plate.

use std::cell::RefCell;
use std::io::BufRead;
use std::rc::Rc;
use std::time::Duration;

use base64::prelude::*;
use gtk4::prelude::*;
use gtk4::{gdk, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, Layer, LayerShell};

#[path = "surfboard_plate/wayland_mask.rs"]
mod wayland_mask;

const APP_ID: &str = "org.surfboard.tooltip";
const DEFAULT_PADDING_X: f64 = 15.0;
const DEFAULT_PADDING_Y: f64 = 6.0;
const DEFAULT_RADIUS: f64 = 5.0;
const DEFAULT_ARROW_HEIGHT: f64 = 8.0;
const DEFAULT_ARROW_HALF: f64 = 6.3;
const DEFAULT_SHOULDER: f64 = 4.0;
const DEFAULT_TIP_RADIUS: f64 = 1.6;
const DEFAULT_INSET: f64 = 1.0;
const DEFAULT_FEATHER: f64 = 1.0;

#[derive(Clone, Copy, Debug)]
struct TooltipShape {
    radius: f64,
    arrow_height: f64,
    arrow_half: f64,
    shoulder: f64,
    tip_radius: f64,
    inset: f64,
    #[allow(dead_code)]
    feather: f64,
    padding_x: f64,
    padding_y: f64,
}

impl Default for TooltipShape {
    fn default() -> Self {
        Self {
            radius: DEFAULT_RADIUS,
            arrow_height: DEFAULT_ARROW_HEIGHT,
            arrow_half: DEFAULT_ARROW_HALF,
            shoulder: DEFAULT_SHOULDER,
            tip_radius: DEFAULT_TIP_RADIUS,
            inset: DEFAULT_INSET,
            feather: DEFAULT_FEATHER,
            padding_x: DEFAULT_PADDING_X,
            padding_y: DEFAULT_PADDING_Y,
        }
    }
}

impl TooltipShape {
    fn normalized(mut self) -> Self {
        self.radius = finite_or(self.radius, DEFAULT_RADIUS).clamp(0.5, 32.0);
        self.arrow_height = finite_or(self.arrow_height, DEFAULT_ARROW_HEIGHT).clamp(1.0, 32.0);
        self.arrow_half = finite_or(self.arrow_half, DEFAULT_ARROW_HALF).clamp(0.5, 32.0);
        self.shoulder =
            finite_or(self.shoulder, DEFAULT_SHOULDER).clamp(0.0, self.arrow_half * 0.8);
        self.tip_radius = finite_or(self.tip_radius, DEFAULT_TIP_RADIUS)
            .clamp(0.0, (self.arrow_height * 0.3).min(self.arrow_half * 0.3));
        self.inset = finite_or(self.inset, DEFAULT_INSET).clamp(0.0, 8.0);
        self.feather = finite_or(self.feather, DEFAULT_FEATHER).clamp(0.25, 4.0);
        self.padding_x = finite_or(self.padding_x, DEFAULT_PADDING_X)
            .round()
            .clamp(0.0, 48.0);
        self.padding_y = finite_or(self.padding_y, DEFAULT_PADDING_Y)
            .round()
            .clamp(0.0, 24.0);
        self
    }

    fn arrow_height_px(self) -> i32 {
        self.arrow_height.ceil().max(1.0) as i32
    }

    fn padding_x_px(self) -> i32 {
        self.padding_x.round() as i32
    }

    fn padding_y_px(self) -> i32 {
        self.padding_y.round() as i32
    }
}

fn finite_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

enum Msg {
    Zone(i32),
    Shape(TooltipShape),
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
    let tooltip_shape = Rc::new(RefCell::new(TooltipShape::default()));
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(
        "window, window.background, window.csd, window.solid-csd { \
         background-color: transparent; background-image: none; \
         box-shadow: none; border: none; outline: none; }\n\
         decoration { background: transparent; border: none; box-shadow: none; }\n\
         .tooltip-label { \
         color: rgba(255, 255, 255, 0.85); \
         font-family: system-ui, sans-serif; \
         font-variation-settings: 'opsz' 19; \
         font-size: 14px; \
         letter-spacing: -0.2px; \
         font-weight: 660; }",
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
        .default_width(1)
        .default_height(1)
        .build();
    window.init_layer_shell();
    window.set_layer(Layer::Top);
    window.set_anchor(Edge::Left, true);
    window.set_anchor(Edge::Bottom, true);
    window.set_exclusive_zone(0);
    // WindowType::Dock so a parked tooltip fades with the dock instead of flying
    // into an effect's window heap; see the icon window in main.rs. ("tooltip" would
    // not do — the heap only excludes Dock/Desktop/Notification.)
    window.set_namespace(Some("dock"));

    let overlay = gtk4::Overlay::new();
    let bubble = gtk4::DrawingArea::new();
    bubble.set_hexpand(true);
    bubble.set_vexpand(true);
    {
        let tooltip_shape = tooltip_shape.clone();
        bubble.set_draw_func(move |_, cr, width, height| {
            cr.set_antialias(gtk4::cairo::Antialias::Best);
            let shape = *tooltip_shape.borrow();

            append_tooltip_path(cr, width as f64, height as f64, shape.inset, &shape);
            cr.set_source_rgba(5.0 / 255.0, 5.0 / 255.0, 5.0 / 255.0, 0.5);
            let _ = cr.fill_preserve();
            cr.set_source_rgb(
                0x12 as f64 / 255.0,
                0x12 as f64 / 255.0,
                0x12 as f64 / 255.0,
            );
            cr.set_line_width(1.0);
            let _ = cr.stroke();

            append_tooltip_path(cr, width as f64, height as f64, shape.inset + 1.0, &shape);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.2);
            cr.set_line_width(1.0);
            let _ = cr.stroke();
        });
    }

    let label = gtk4::Label::new(None);
    label.add_css_class("tooltip-label");
    label.set_margin_start(DEFAULT_PADDING_X as i32);
    label.set_margin_end(DEFAULT_PADDING_X as i32);
    label.set_margin_top(DEFAULT_PADDING_Y as i32);
    label.set_margin_bottom(DEFAULT_PADDING_Y as i32);
    label.set_xalign(0.5);
    label.set_single_line_mode(true);
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    label.set_halign(gtk4::Align::Center);
    label.set_valign(gtk4::Align::Start);
    overlay.set_child(Some(&bubble));
    overlay.add_overlay(&label);
    window.set_child(Some(&overlay));

    // Keep one mapped surface and park it offscreen when hidden. Remapping made
    // the compositor briefly reuse stale blur content at tooltip boundaries.
    window.set_margin(Edge::Left, monitor_width() + 64);
    window.set_margin(Edge::Bottom, 0);
    window.present();

    let effect = Rc::new(RefCell::new(None::<wayland_mask::SurfaceEffect>));
    {
        let effect = effect.clone();
        let tooltip_shape = tooltip_shape.clone();
        window.add_tick_callback(move |window, _| {
            if let Some(surface) = window.surface() {
                surface.set_input_region(&gtk4::cairo::Region::create());
            }
            if let Some(surface_effect) = wayland_mask::SurfaceEffect::new(window) {
                let shape = *tooltip_shape.borrow();
                surface_effect.apply(&tooltip_region_spans(
                    1,
                    1 + shape.arrow_height_px(),
                    &shape,
                ));
                *effect.borrow_mut() = Some(surface_effect);
                window.queue_draw();
            }
            glib::ControlFlow::Break
        });
    }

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
                Some("shape") => {
                    let radius = it.next().and_then(|s| s.parse().ok());
                    let arrow_height = it.next().and_then(|s| s.parse().ok());
                    let arrow_half = it.next().and_then(|s| s.parse().ok());
                    let shoulder = it.next().and_then(|s| s.parse().ok());
                    let tip_radius = it.next().and_then(|s| s.parse().ok());
                    let inset = it.next().and_then(|s| s.parse().ok());
                    let feather = it.next().and_then(|s| s.parse().ok());
                    let padding_x = it.next().and_then(|s| s.parse().ok());
                    let padding_y = it.next().and_then(|s| s.parse().ok());
                    if let (
                        Some(radius),
                        Some(arrow_height),
                        Some(arrow_half),
                        Some(shoulder),
                        Some(tip_radius),
                        Some(inset),
                        Some(feather),
                        Some(padding_x),
                        Some(padding_y),
                    ) = (
                        radius,
                        arrow_height,
                        arrow_half,
                        shoulder,
                        tip_radius,
                        inset,
                        feather,
                        padding_x,
                        padding_y,
                    ) {
                        let _ = tx.send_blocking(Msg::Shape(
                            TooltipShape {
                                radius,
                                arrow_height,
                                arrow_half,
                                shoulder,
                                tip_radius,
                                inset,
                                feather,
                                padding_x,
                                padding_y,
                            }
                            .normalized(),
                        ));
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
        let mut current_tooltip: Option<(i32, i32)> = None;
        while let Ok(msg) = rx.recv().await {
            match msg {
                Msg::Zone(zone) => current_zone = zone,
                Msg::Shape(next_shape) => {
                    *tooltip_shape.borrow_mut() = next_shape;
                    label.set_margin_start(next_shape.padding_x_px());
                    label.set_margin_end(next_shape.padding_x_px());
                    label.set_margin_top(next_shape.padding_y_px());
                    label.set_margin_bottom(next_shape.padding_y_px());
                    if let Some((w, body_h)) = current_tooltip {
                        let total_h = body_h + next_shape.arrow_height_px();
                        overlay.set_size_request(w, total_h);
                        bubble.set_size_request(w, total_h);
                        label.set_size_request(
                            (w - next_shape.padding_x_px() * 2).max(1),
                            (body_h - next_shape.padding_y_px() * 2).max(1),
                        );
                        window.set_size_request(w, total_h);
                        if let Some(effect) = effect.borrow().as_ref() {
                            effect.apply(&tooltip_region_spans(w, total_h, &next_shape));
                        }
                        window.queue_draw();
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
                        current_tooltip = None;
                        window.set_margin(Edge::Left, monitor_width() + 64);
                        continue;
                    }

                    let w = w.max(1);
                    let body_h = h.max(1);
                    current_tooltip = Some((w, body_h));
                    let shape = *tooltip_shape.borrow();
                    let total_h = body_h + shape.arrow_height_px();
                    label.set_label(&name);
                    overlay.set_size_request(w, total_h);
                    bubble.set_size_request(w, total_h);
                    label.set_size_request(
                        (w - shape.padding_x_px() * 2).max(1),
                        (body_h - shape.padding_y_px() * 2).max(1),
                    );
                    window.set_size_request(w, total_h);
                    if let Some(effect) = effect.borrow().as_ref() {
                        effect.apply(&tooltip_region_spans(w, total_h, &shape));
                    }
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

fn append_tooltip_path(
    cr: &gtk4::cairo::Context,
    width: f64,
    height: f64,
    inset: f64,
    shape: &TooltipShape,
) {
    const KAPPA: f64 = 0.552_284_749_8;

    let left = inset;
    let top = inset;
    let right = (width - inset).max(left);
    let tip_y = (height - inset).max(top);
    let body_bottom = (height - shape.arrow_height - inset).max(top);
    let radius = shape
        .radius
        .min((right - left) / 2.0)
        .min((body_bottom - top) / 2.0)
        .max(0.0);
    let handle = radius * KAPPA;
    let cx = (left + right) / 2.0;
    let arrow_half = shape.arrow_half.min((right - left) * 0.22).max(0.0);
    let shoulder = shape.shoulder.min(arrow_half * 0.8);
    let tip_radius = shape
        .tip_radius
        .min((tip_y - body_bottom) * 0.3)
        .min(arrow_half * 0.3)
        .max(0.0);

    cr.new_sub_path();
    cr.move_to(left + radius, top);
    cr.line_to(right - radius, top);
    cr.curve_to(
        right - radius + handle,
        top,
        right,
        top + radius - handle,
        right,
        top + radius,
    );
    cr.line_to(right, body_bottom - radius);
    cr.curve_to(
        right,
        body_bottom - radius + handle,
        right - radius + handle,
        body_bottom,
        right - radius,
        body_bottom,
    );

    // Keep each shoulder fillet outside the body baseline while it turns into
    // the arrow flank. Pulling these controls upward rounds the inside of the
    // joint instead and makes the pointer look pinched into the bubble.
    cr.line_to(cx + arrow_half + shoulder, body_bottom);
    cr.curve_to(
        cx + arrow_half + shoulder * 0.325,
        body_bottom,
        cx + arrow_half + shoulder * 0.175,
        body_bottom + shoulder * 0.35,
        cx + arrow_half - shoulder * 0.25,
        body_bottom + shoulder * 0.55,
    );
    cr.line_to(cx + tip_radius * 1.15, tip_y - tip_radius);
    cr.curve_to(
        cx + tip_radius * 0.85,
        tip_y - tip_radius * 0.35,
        cx + tip_radius * 0.45,
        tip_y,
        cx,
        tip_y,
    );
    cr.curve_to(
        cx - tip_radius * 0.45,
        tip_y,
        cx - tip_radius * 0.85,
        tip_y - tip_radius * 0.35,
        cx - tip_radius * 1.15,
        tip_y - tip_radius,
    );
    cr.line_to(
        cx - arrow_half + shoulder * 0.25,
        body_bottom + shoulder * 0.55,
    );
    cr.curve_to(
        cx - arrow_half - shoulder * 0.175,
        body_bottom + shoulder * 0.35,
        cx - arrow_half - shoulder * 0.325,
        body_bottom,
        cx - arrow_half - shoulder,
        body_bottom,
    );

    cr.line_to(left + radius, body_bottom);
    cr.curve_to(
        left + radius - handle,
        body_bottom,
        left,
        body_bottom - radius + handle,
        left,
        body_bottom - radius,
    );
    cr.line_to(left, top + radius);
    cr.curve_to(
        left,
        top + radius - handle,
        left + radius - handle,
        top,
        left + radius,
        top,
    );
    cr.close_path();
}

fn tooltip_region_spans(
    width: i32,
    height: i32,
    shape: &TooltipShape,
) -> Vec<wayland_mask::SpanRect> {
    if width <= 0 || height <= 0 {
        return Vec::new();
    }
    let Ok(surface) = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::A8, 1, 1) else {
        return vec![wayland_mask::SpanRect {
            x: 0,
            y: 0,
            width,
            height,
        }];
    };
    let Ok(cr) = gtk4::cairo::Context::new(&surface) else {
        return Vec::new();
    };
    append_tooltip_path(&cr, width as f64, height as f64, 0.0, shape);

    let mut rows = Vec::with_capacity(height as usize);
    for y in 0..height {
        let first =
            (0..width).find(|x| cr.in_fill(*x as f64 + 0.5, y as f64 + 0.5).unwrap_or(false));
        let last = (0..width)
            .rev()
            .find(|x| cr.in_fill(*x as f64 + 0.5, y as f64 + 0.5).unwrap_or(false));
        if let (Some(x), Some(end)) = (first, last) {
            rows.push(wayland_mask::SpanRect {
                x,
                y,
                width: end - x + 1,
                height: 1,
            });
        }
    }

    let mut merged: Vec<wayland_mask::SpanRect> = Vec::new();
    for row in rows {
        if let Some(last) = merged.last_mut() {
            if last.x == row.x && last.width == row.width && last.y + last.height == row.y {
                last.height += 1;
                continue;
            }
        }
        merged.push(row);
    }
    merged
}

fn monitor_width() -> i32 {
    gdk::Display::default()
        .and_then(|display| display.monitors().item(0))
        .and_then(|obj| obj.downcast::<gdk::Monitor>().ok())
        .map(|monitor| monitor.geometry().width())
        .unwrap_or(1920)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_region_includes_body_and_centered_arrow() {
        let width = 120;
        let height = 36;
        let spans = tooltip_region_spans(width, height, &TooltipShape::default());

        assert!(spans.iter().any(|span| {
            span.y <= 12
                && span.y + span.height > 12
                && span.x <= width / 2
                && span.x + span.width > width / 2
        }));
        assert!(spans.iter().any(|span| {
            span.y + span.height == height && span.x <= width / 2 && span.x + span.width > width / 2
        }));
        assert!(!spans.iter().any(|span| {
            span.y + span.height == height && (span.x == 0 || span.x + span.width == width)
        }));
    }
}
