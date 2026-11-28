//! Native tooltip surface for the dock. It is a separate process so KWin and
//! Better Blur DX can identify and configure it independently from the plate.

use std::cell::{Cell, RefCell};
use std::io::BufRead;
use std::rc::Rc;

use base64::prelude::*;
use gtk4::prelude::*;
use gtk4::{gdk, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, Layer, LayerShell};

// gtk4-layer-shell interposes Wayland symbols and must be loaded before
// libwayland-client (which wayland-client's system backend links) or it
// cannot assign layer-surface roles. Linked here, not by build.rs, so the
// host binary links no GTK (docs/gtk-free-host.md).
#[link(name = "gtk4-layer-shell")]
extern "C" {}

#[path = "surfboard_plate/wayland_mask.rs"]
mod wayland_mask;
#[path = "surfboard_tooltip/paint.rs"]
mod paint;
#[path = "surfboard_tooltip/fade.rs"]
mod fade;
#[path = "surfboard_tooltip/backdrop.rs"]
mod backdrop;

const APP_ID: &str = "dock.surfboard.tooltip";
const DEFAULT_PADDING_X: f64 = 15.0;
const DEFAULT_PADDING_Y: f64 = 6.0;
const DEFAULT_RADIUS: f64 = 5.0;
const DEFAULT_K: f64 = 0.8;
const DEFAULT_ARROW_HEIGHT: f64 = 8.0;
const DEFAULT_ARROW_HALF: f64 = 6.3;
const DEFAULT_SHOULDER: f64 = 4.0;
const DEFAULT_TIP_RADIUS: f64 = 1.6;
const DEFAULT_INSET: f64 = 1.0;
const DEFAULT_FEATHER: f64 = 1.0;
const ARROW_FLANK_BUDGET: f64 = 0.98;
const ARROW_SHOULDER_RESERVE: f64 = 0.125;
const ARROW_BODY_CLEARANCE: f64 = 2.0;
const SCREEN_EDGE_MARGIN: i32 = 4;

#[derive(Clone, Copy, Debug)]
struct TooltipShape {
    radius: f64,
    k: f64,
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
            k: DEFAULT_K,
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
        self.k = finite_or(self.k, DEFAULT_K).clamp(0.552_284_749_8, 0.95);
        self.arrow_height = finite_or(self.arrow_height, DEFAULT_ARROW_HEIGHT).clamp(0.0, 32.0);
        self.arrow_half = finite_or(self.arrow_half, DEFAULT_ARROW_HALF).clamp(0.5, 32.0);
        self.shoulder = finite_or(self.shoulder, DEFAULT_SHOULDER).clamp(0.0, 32.0);
        self.tip_radius = finite_or(self.tip_radius, DEFAULT_TIP_RADIUS).clamp(0.0, 32.0);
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
        self.arrow_height.ceil().max(0.0) as i32
    }

    fn padding_x_px(self) -> i32 {
        self.padding_x.round() as i32
    }

    fn padding_y_px(self) -> i32 {
        self.padding_y.round() as i32
    }
}

/// One coherent rounded-arrow solution. Shoulder and tip rounding both consume
/// distance along the same flank. As tip rounding approaches its maximum it
/// progressively owns that flank while preserving a short shoulder transition,
/// producing a smooth bump without allowing the two curves to overlap or fold.
#[derive(Clone, Copy, Debug)]
struct ArrowCurve {
    half: f64,
    shoulder: f64,
    tip: f64,
    tip_control: f64,
    apex_height: f64,
    ux: f64,
    uy: f64,
}

impl ArrowCurve {
    fn new(shape: &TooltipShape, body_width: f64, body_radius: f64) -> Option<Self> {
        let height = shape.arrow_height.max(0.0);
        if height <= f64::EPSILON {
            return None;
        }

        let half = shape.arrow_half.min(body_width * 0.22).max(0.0);
        let flank = half.hypot(height);
        if flank <= f64::EPSILON {
            return None;
        }

        let body_room =
            (body_width * 0.5 - body_radius - half - ARROW_BODY_CLEARANCE).max(0.0);
        let requested_shoulder = shape.shoulder.max(0.0).min(body_room);
        let requested_tip = shape.tip_radius.max(0.0);
        let budget = flank * ARROW_FLANK_BUDGET;
        let shoulder_reserve = requested_shoulder.min(budget * ARROW_SHOULDER_RESERVE);
        let tip = requested_tip.min((budget - shoulder_reserve).max(0.0));
        let shoulder = requested_shoulder.min((budget - tip).max(0.0));
        // A true circular fillet cuts the original polygon tip off instead of
        // forcing the curve through it. `tip` is the tangent distance consumed
        // on each flank; this derives the matching circle and cubic handle.
        let tip_circle_radius = tip * half / height;
        let tip_half_arc = height.atan2(half);
        let tip_control = 4.0 / 3.0 * tip_circle_radius * (tip_half_arc / 4.0).tan();
        let apex_height = (height - (flank - half) / height * tip).max(0.0);

        Some(Self {
            half,
            shoulder,
            tip,
            tip_control,
            apex_height,
            ux: -half / flank,
            uy: height / flank,
        })
    }

    fn extent(self) -> f64 {
        self.half + self.shoulder
    }

    fn center_x(self, width: f64, inset: f64, radius: f64, offset: f64) -> f64 {
        let room =
            (width / 2.0 - inset - radius - self.extent() - ARROW_BODY_CLEARANCE).max(0.0);
        width / 2.0 + offset.clamp(-room, room)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TooltipOutlineStyle {
    Dual,
    Glass,
}

impl TooltipOutlineStyle {
    fn from_name(value: &str) -> Self {
        match value {
            "glass" => Self::Glass,
            _ => Self::Dual,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct TooltipFill {
    rgb: (f64, f64, f64),
    opacity: f64,
}

impl Default for TooltipFill {
    fn default() -> Self {
        Self {
            rgb: (5.0 / 255.0, 5.0 / 255.0, 5.0 / 255.0),
            opacity: 0.5,
        }
    }
}

impl TooltipFill {
    fn normalized(mut self) -> Self {
        self.rgb = normalized_rgb(self.rgb);
        self.opacity = finite_or(self.opacity, 0.5).clamp(0.0, 1.0);
        self
    }
}

#[derive(Clone, Copy, Debug)]
struct TooltipOutline {
    style: TooltipOutlineStyle,
    outer: (f64, f64, f64),
    inner: (f64, f64, f64),
    glass: paint::GlassPaint,
}

impl Default for TooltipOutline {
    fn default() -> Self {
        Self {
            style: TooltipOutlineStyle::Dual,
            outer: (
                0x12 as f64 / 255.0,
                0x12 as f64 / 255.0,
                0x12 as f64 / 255.0,
            ),
            inner: (1.0, 1.0, 1.0),
            glass: paint::GlassPaint::default(),
        }
    }
}

impl TooltipOutline {
    fn normalized(mut self) -> Self {
        self.outer = normalized_rgb(self.outer);
        self.inner = normalized_rgb(self.inner);
        self.glass = self.glass.normalized();
        self
    }

    fn cubic_k(self, shape: TooltipShape) -> f64 {
        match self.style {
            TooltipOutlineStyle::Dual => 0.552_284_749_8,
            TooltipOutlineStyle::Glass => shape.k,
        }
    }
}

fn normalized_rgb((red, green, blue): (f64, f64, f64)) -> (f64, f64, f64) {
    fn channel(value: f64) -> f64 {
        if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
    (channel(red), channel(green), channel(blue))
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
    Style(TooltipFill),
    Outline(TooltipOutline),
    /// The backdrop probe's luma behind the tooltip (backdrop.rs).
    Backdrop(f64),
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
    let arrow_offset = Rc::new(Cell::new(0.0));
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(
        "window, window.background, window.csd, window.solid-csd { \
         background-color: transparent; background-image: none; \
         box-shadow: none; border: none; outline: none; }\n\
         decoration { background: transparent; border: none; box-shadow: none; }\n\
         .tooltip-label { \
         color: rgba(255, 255, 255, 0.85); \
         transition: color 150ms ease-in-out; \
         font-family: system-ui, sans-serif; \
         font-variation-settings: 'opsz' 19; \
         font-size: 14px; \
         letter-spacing: 0px; \
         font-weight: 550; }\n\
         .tooltip-label.dark { color: rgb(0, 0, 0); }",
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
    // into an effect's window heap; see create_edge_trigger in main.rs. ("tooltip" would
    // not do — the heap only excludes Dock/Desktop/Notification.)
    window.set_namespace(Some("dock"));

    let overlay = gtk4::Overlay::new();
    let bubble = gtk4::DrawingArea::new();
    bubble.set_hexpand(true);
    bubble.set_vexpand(true);
    let tooltip_fill = Rc::new(RefCell::new(TooltipFill::default()));
    let tooltip_outline = Rc::new(RefCell::new(TooltipOutline::default()));
    {
        let tooltip_shape = tooltip_shape.clone();
        let tooltip_fill = tooltip_fill.clone();
        let tooltip_outline = tooltip_outline.clone();
        let arrow_offset = arrow_offset.clone();
        bubble.set_draw_func(move |_, cr, width, height| {
            cr.set_antialias(gtk4::cairo::Antialias::Best);
            let shape = *tooltip_shape.borrow();
            let fill = *tooltip_fill.borrow();
            let outline = *tooltip_outline.borrow();
            let cubic_k = outline.cubic_k(shape);
            let (width, height) = (width as f64, height as f64);
            let arrow_offset = arrow_offset.get();

            append_tooltip_path(
                cr, width, height, shape.inset, &shape, cubic_k, arrow_offset,
            );
            cr.set_source_rgba(fill.rgb.0, fill.rgb.1, fill.rgb.2, fill.opacity);
            match outline.style {
                TooltipOutlineStyle::Dual => {
                    let _ = cr.fill_preserve();
                    cr.set_source_rgb(outline.outer.0, outline.outer.1, outline.outer.2);
                    cr.set_line_width(1.0);
                    let _ = cr.stroke();

                    append_tooltip_path(
                        cr,
                        width,
                        height,
                        shape.inset + 1.0,
                        &shape,
                        cubic_k,
                        arrow_offset,
                    );
                    cr.set_source_rgba(
                        outline.inner.0,
                        outline.inner.1,
                        outline.inner.2,
                        0.2,
                    );
                    cr.set_line_width(1.0);
                    let _ = cr.stroke();
                }
                TooltipOutlineStyle::Glass => {
                    let _ = cr.fill();
                    let body_bottom = (height - shape.arrow_height - shape.inset)
                        .max(shape.inset);
                    let body_radius = shape
                        .radius
                        .min((width - shape.inset * 2.0) / 2.0)
                        .min((body_bottom - shape.inset) / 2.0)
                        .max(0.0);
                    let arrow = ArrowCurve::new(
                        &shape,
                        (width - shape.inset * 2.0).max(0.0),
                        body_radius,
                    );
                    paint::draw_glass_outline(
                        cr,
                        width,
                        height,
                        shape.radius,
                        paint::GlassGeometry {
                            body_bottom,
                            arrow_center_x: arrow
                                .map(|curve| {
                                    curve.center_x(width, shape.inset, body_radius, arrow_offset)
                                })
                                .unwrap_or(width / 2.0),
                            arrow_gap_half: arrow.map(ArrowCurve::extent).unwrap_or(0.0),
                            arrow_shoulder: arrow.map(|curve| curve.shoulder).unwrap_or(0.0),
                            arrow_height: arrow.map(|curve| curve.apex_height).unwrap_or(0.0),
                        },
                        &outline.glass,
                        &|cr, inset| {
                            append_tooltip_path(
                                cr,
                                width,
                                height,
                                inset.max(shape.inset),
                                &shape,
                                cubic_k,
                                arrow_offset,
                            )
                        },
                        &|cr, inset| {
                            append_tooltip_body_path(
                                cr,
                                width,
                                height,
                                inset.max(shape.inset),
                                &shape,
                                cubic_k,
                            )
                        },
                    );
                }
            }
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
    // The compositor blur region rides on the content under GTK 4.24
    // (wayland_mask::BlurRegion).
    window.set_child(Some(&wayland_mask::BlurRegion::new(&overlay)));

    // Keep one mapped surface and park it offscreen when hidden. Remapping made
    // the compositor briefly reuse stale blur content at tooltip boundaries.
    window.set_margin(Edge::Left, monitor_width(&window) + 64);
    window.set_margin(Edge::Bottom, 0);
    // Install alpha before the first buffer is mapped. Content and Better
    // Blur consume the same committed multiplier, including the final zero.
    WidgetExt::realize(&window);
    if let Some(surface) = window.surface() {
        surface.set_input_region(&gtk4::cairo::Region::create());
    }
    let effect = Rc::new(RefCell::new(wayland_mask::SurfaceEffect::with_opacity(
        &window, 0.0,
    )));
    {
        let effect = effect.clone();
        window.connect_unrealize(move |_| {
            // Alpha objects must be destroyed before GTK destroys wl_surface.
            effect.borrow_mut().take();
        });
    }
    window.present();

    let fade = Rc::new(RefCell::new(fade::Fade::default()));
    let ticking = Rc::new(Cell::new(false));
    // Run the fade on the frame clock until it settles (one tick at a time).
    let arm_fade: Rc<dyn Fn()> = {
        let window = window.clone();
        let bubble = bubble.clone();
        let effect = effect.clone();
        let fade = fade.clone();
        let ticking = ticking.clone();
        Rc::new(move || {
            if ticking.replace(true) {
                return;
            }
            let effect = effect.clone();
            let bubble = bubble.clone();
            let fade = fade.clone();
            let ticking = ticking.clone();
            window.add_tick_callback(move |window, clock| {
                let now = clock.frame_time();
                let fade = *fade.borrow();
                if let Some(effect) = effect.borrow().as_ref() {
                    effect.set_opacity(fade.value(now));
                }
                if fade.hidden(now) {
                    window.set_margin(Edge::Left, monitor_width(window) + 64);
                }
                // Invalidate the Cairo node itself, not just its parent.
                // This also commits the protocol alpha and full damage.
                bubble.queue_draw();
                if let Some(surface) = window.surface() {
                    surface.queue_render();
                }
                if fade.finished(now) {
                    ticking.set(false);
                    glib::ControlFlow::Break
                } else {
                    glib::ControlFlow::Continue
                }
            });
        })
    };

    let start_fade: Rc<dyn Fn(bool)> = {
        let window = window.clone();
        let effect = effect.clone();
        let fade = fade.clone();
        let arm_fade = arm_fade.clone();
        Rc::new(move |visible| {
            if !effect
                .borrow()
                .as_ref()
                .is_some_and(|effect| effect.has_opacity())
            {
                // Older compositors retain the immediate show/hide behavior;
                // a widget-only fade would leave compositor blur behind.
                if !visible {
                    window.set_margin(Edge::Left, monitor_width(&window) + 64);
                }
                return;
            }
            fade.borrow_mut().retarget(visible, glib::monotonic_time());
            arm_fade();
        })
    };

    // The mask for the bubble's allocation: its blur region (the alpha
    // multiplier is the fade's).
    let apply_region: Rc<dyn Fn(i32, i32)> = {
        let effect = effect.clone();
        let tooltip_shape = tooltip_shape.clone();
        let tooltip_outline = tooltip_outline.clone();
        let arrow_offset = arrow_offset.clone();
        Rc::new(move |w, h| {
            if let Some(effect) = effect.borrow().as_ref() {
                let shape = *tooltip_shape.borrow();
                effect.apply(&tooltip_region_spans(
                    w,
                    h,
                    &shape,
                    tooltip_outline.borrow().cubic_k(shape),
                    arrow_offset.get(),
                ));
                effect.damage();
            }
        })
    };

    // Re-maps (2026-11-13, docs/qml-dock-port.md "Output loss"): when an
    // output goes away, gtk-layer-shell maps this window again on a new
    // GdkSurface. The empty input region and the fade's alpha object belonged
    // to the old one (the alpha object is dropped on unrealize, above): build
    // both again before the new surface maps, at the fade's current opacity,
    // with its mask, and let an unfinished fade run on.
    {
        let effect = effect.clone();
        let fade = fade.clone();
        let ticking = ticking.clone();
        let arm_fade = arm_fade.clone();
        let apply_region = apply_region.clone();
        let bubble = bubble.clone();
        window.connect_realize(move |window| {
            if let Some(surface) = window.surface() {
                surface.set_input_region(&gtk4::cairo::Region::create());
            }
            let now = glib::monotonic_time();
            let opacity = fade.borrow().value(now);
            let rebuilt = wayland_mask::SurfaceEffect::with_opacity(window, opacity);
            eprintln!(
                "[tooltip] surface made anew: input region and fade rebuilt \
                 (opacity {opacity:.2}, alpha {})",
                rebuilt.as_ref().is_some_and(|effect| effect.has_opacity())
            );
            *effect.borrow_mut() = rebuilt;
            apply_region(bubble.width(), bubble.height());
            // A tick installed before the unrealize may not survive it.
            if !fade.borrow().finished(now) {
                ticking.set(false);
                arm_fade();
            }
        });
    }

    // Apply the mask to the allocation that is actually being painted. A
    // requested size can precede its Wayland configure by a frame.
    {
        let apply_region = apply_region.clone();
        bubble.connect_resize(move |_, w, h| apply_region(w, h));
    }

    let (tx, rx) = async_channel::unbounded::<Msg>();
    // Dark text over light backdrops: the effect's backdrop probe on this
    // window's text band (backdrop.rs). None without a session bus.
    let probe = backdrop::Probe::spawn(DEFAULT_PADDING_Y, tx.clone(), Msg::Backdrop);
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
                Some("style") => {
                    let red = it.next().and_then(|value| value.parse().ok());
                    let green = it.next().and_then(|value| value.parse().ok());
                    let blue = it.next().and_then(|value| value.parse().ok());
                    let opacity = it.next().and_then(|value| value.parse().ok());
                    if let (Some(red), Some(green), Some(blue), Some(opacity)) =
                        (red, green, blue, opacity)
                    {
                        let _ = tx.send_blocking(Msg::Style(
                            TooltipFill {
                                rgb: (red, green, blue),
                                opacity,
                            }
                            .normalized(),
                        ));
                    }
                }
                Some("outline") => {
                    let style = it.next().map(TooltipOutlineStyle::from_name);
                    let outer_red = it.next().and_then(|value| value.parse().ok());
                    let outer_green = it.next().and_then(|value| value.parse().ok());
                    let outer_blue = it.next().and_then(|value| value.parse().ok());
                    let inner_red = it.next().and_then(|value| value.parse().ok());
                    let inner_green = it.next().and_then(|value| value.parse().ok());
                    let inner_blue = it.next().and_then(|value| value.parse().ok());
                    let deep_depth = it.next().and_then(|value| value.parse().ok());
                    let deep_light = it.next().and_then(|value| value.parse().ok());
                    let rim_depth = it.next().and_then(|value| value.parse().ok());
                    let rim_light = it.next().and_then(|value| value.parse().ok());
                    let outer_width = it.next().and_then(|value| value.parse().ok());
                    let outer_opacity = it.next().and_then(|value| value.parse().ok());
                    let glass_defaults = paint::GlassPaint::default();
                    let outer_plus_darker = it
                        .next()
                        .and_then(|value| value.parse::<u8>().ok())
                        .map(|value| value != 0)
                        .unwrap_or(glass_defaults.outer_plus_darker);
                    let outer_center_strength = it
                        .next()
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(glass_defaults.outer_center_strength);
                    let outer_corner_reach = it
                        .next()
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(glass_defaults.outer_corner_reach);
                    if let (
                        Some(style),
                        Some(outer_red),
                        Some(outer_green),
                        Some(outer_blue),
                        Some(inner_red),
                        Some(inner_green),
                        Some(inner_blue),
                        Some(deep_depth),
                        Some(deep_light),
                        Some(rim_depth),
                        Some(rim_light),
                        Some(outer_width),
                        Some(outer_opacity),
                    ) = (
                        style,
                        outer_red,
                        outer_green,
                        outer_blue,
                        inner_red,
                        inner_green,
                        inner_blue,
                        deep_depth,
                        deep_light,
                        rim_depth,
                        rim_light,
                        outer_width,
                        outer_opacity,
                    ) {
                        let _ = tx.send_blocking(Msg::Outline(
                            TooltipOutline {
                                style,
                                outer: (outer_red, outer_green, outer_blue),
                                inner: (inner_red, inner_green, inner_blue),
                                glass: paint::GlassPaint {
                                    deep_depth,
                                    deep_light,
                                    rim_depth,
                                    rim_light,
                                    outer_width,
                                    outer_opacity,
                                    outer_plus_darker,
                                    outer_center_strength,
                                    outer_corner_reach,
                                },
                            }
                            .normalized(),
                        ));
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
                    let k = it
                        .next()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(DEFAULT_K);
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
                                k,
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
        // The last probed backdrop and whether the text is dark over it.
        let mut backdrop_luma: Option<f64> = None;
        let mut dark_text = false;
        let retone = |backdrop_luma: Option<f64>, dark_text: &mut bool| {
            let Some(luma) = backdrop_luma else { return };
            let fill = *tooltip_fill.borrow();
            let next = backdrop::next_dark(*dark_text, backdrop::under_text(luma, fill.rgb, fill.opacity));
            if next != *dark_text {
                *dark_text = next;
                if next {
                    label.add_css_class("dark");
                } else {
                    label.remove_css_class("dark");
                }
            }
        };
        while let Ok(msg) = rx.recv().await {
            match msg {
                Msg::Zone(zone) => current_zone = zone,
                Msg::Style(next_fill) => {
                    *tooltip_fill.borrow_mut() = next_fill;
                    retone(backdrop_luma, &mut dark_text);
                    bubble.queue_draw();
                }
                Msg::Backdrop(luma) => {
                    backdrop_luma = Some(luma);
                    retone(backdrop_luma, &mut dark_text);
                }
                Msg::Outline(next_outline) => {
                    *tooltip_outline.borrow_mut() = next_outline;
                    if let Some((w, body_h)) = current_tooltip {
                        let shape = *tooltip_shape.borrow();
                        let total_h = body_h + shape.arrow_height_px();
                        if let Some(effect) = effect.borrow().as_ref() {
                            effect.apply(&tooltip_region_spans(
                                w,
                                total_h,
                                &shape,
                                next_outline.cubic_k(shape),
                                arrow_offset.get(),
                            ));
                        }
                    }
                    bubble.queue_draw();
                }
                Msg::Shape(next_shape) => {
                    *tooltip_shape.borrow_mut() = next_shape;
                    if let Some(probe) = probe.as_ref() {
                        probe.set_padding_y(next_shape.padding_y);
                    }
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
                        window.set_default_size(w, total_h);
                        if let Some(effect) = effect.borrow().as_ref() {
                            effect.apply(&tooltip_region_spans(
                                w,
                                total_h,
                                &next_shape,
                                tooltip_outline.borrow().cubic_k(next_shape),
                                arrow_offset.get(),
                            ));
                        }
                        bubble.queue_draw();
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
                        start_fade(false);
                        continue;
                    }

                    // Auto-fit can put icons close to either screen edge. Keep
                    // the body inside the output and move its pointer back
                    // toward the icon by the amount the body was displaced.
                    let screen_w = monitor_width(&window).max(1);
                    let edge = SCREEN_EDGE_MARGIN.min((screen_w - 1) / 2);
                    let w = w.clamp(1, screen_w - edge * 2);
                    let centered_left = screen_w / 2 + cx - w / 2;
                    let left = centered_left.clamp(edge, screen_w - w - edge);
                    arrow_offset.set(f64::from(centered_left - left));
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
                    window.set_default_size(w, total_h);
                    if let Some(effect) = effect.borrow().as_ref() {
                        effect.apply(&tooltip_region_spans(
                            w,
                            total_h,
                            &shape,
                            tooltip_outline.borrow().cubic_k(shape),
                            arrow_offset.get(),
                        ));
                        // Label-only changes need full background damage too.
                        effect.damage();
                    }
                    window.set_margin(Edge::Left, left);
                    window.set_margin(Edge::Bottom, (bottom - current_zone).max(0));

                    bubble.queue_draw();
                    start_fade(true);
                }
                Msg::Quit => {
                    // Parking also makes teardown immediate during a fade.
                    window.set_margin(Edge::Left, monitor_width(&window) + 64);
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
    cubic_k: f64,
    arrow_offset: f64,
) {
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
    let handle = radius * cubic_k;
    let arrow = ArrowCurve::new(shape, right - left, radius);
    let cx = arrow
        .map(|curve| curve.center_x(width, inset, radius, arrow_offset))
        .unwrap_or(width / 2.0);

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

    if let Some(arrow) = arrow {
        let shoulder_start_x = cx + arrow.extent();
        let shoulder_end_x = cx + arrow.half + arrow.ux * arrow.shoulder;
        let shoulder_end_y = body_bottom + arrow.uy * arrow.shoulder;
        let tip_start_x = cx - arrow.ux * arrow.tip;
        let tip_start_y = tip_y - arrow.uy * arrow.tip;
        let apex_y = body_bottom + arrow.apex_height;

        cr.line_to(shoulder_start_x, body_bottom);
        cr.curve_to(
            cx + arrow.half + arrow.shoulder / 3.0,
            body_bottom,
            cx + arrow.half + arrow.ux * arrow.shoulder / 3.0,
            body_bottom + arrow.uy * arrow.shoulder / 3.0,
            shoulder_end_x,
            shoulder_end_y,
        );
        cr.line_to(tip_start_x, tip_start_y);
        cr.curve_to(
            tip_start_x + arrow.ux * arrow.tip_control,
            tip_start_y + arrow.uy * arrow.tip_control,
            cx + arrow.tip_control,
            apex_y,
            cx,
            apex_y,
        );
        cr.curve_to(
            cx - arrow.tip_control,
            apex_y,
            2.0 * cx - (tip_start_x + arrow.ux * arrow.tip_control),
            tip_start_y + arrow.uy * arrow.tip_control,
            2.0 * cx - tip_start_x,
            tip_start_y,
        );
        cr.line_to(2.0 * cx - shoulder_end_x, shoulder_end_y);
        cr.curve_to(
            cx - arrow.half - arrow.ux * arrow.shoulder / 3.0,
            body_bottom + arrow.uy * arrow.shoulder / 3.0,
            cx - arrow.half - arrow.shoulder / 3.0,
            body_bottom,
            2.0 * cx - shoulder_start_x,
            body_bottom,
        );
    }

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

fn append_tooltip_body_path(
    cr: &gtk4::cairo::Context,
    width: f64,
    height: f64,
    inset: f64,
    shape: &TooltipShape,
    cubic_k: f64,
) {
    let left = inset;
    let top = inset;
    let right = (width - inset).max(left);
    let bottom = (height - shape.arrow_height - inset).max(top);
    let radius = shape
        .radius
        .min((right - left) / 2.0)
        .min((bottom - top) / 2.0)
        .max(0.0);
    let handle = radius * cubic_k;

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
    cr.line_to(right, bottom - radius);
    cr.curve_to(
        right,
        bottom - radius + handle,
        right - radius + handle,
        bottom,
        right - radius,
        bottom,
    );
    cr.line_to(left + radius, bottom);
    cr.curve_to(
        left + radius - handle,
        bottom,
        left,
        bottom - radius + handle,
        left,
        bottom - radius,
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
    cubic_k: f64,
    arrow_offset: f64,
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
    append_tooltip_path(
        &cr,
        width as f64,
        height as f64,
        0.0,
        shape,
        cubic_k,
        arrow_offset,
    );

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

fn monitor_width(window: &ApplicationWindow) -> i32 {
    window
        .monitor()
        .or_else(|| {
            let surface = window.surface()?;
            surface.display().monitor_at_surface(&surface)
        })
        .or_else(|| {
            gdk::Display::default()?
                .monitors()
                .item(0)?
                .downcast::<gdk::Monitor>()
                .ok()
        })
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
        let shape = TooltipShape::default();
        let spans = tooltip_region_spans(width, height, &shape, 0.552_284_749_8, 0.0);

        assert!(spans.iter().any(|span| {
            span.y <= 12
                && span.y + span.height > 12
                && span.x <= width / 2
                && span.x + span.width > width / 2
        }));
        assert!(spans.iter().any(|span| {
            span.y + span.height >= height - 1
                && span.x <= width / 2
                && span.x + span.width > width / 2
        }));
        assert!(!spans.iter().any(|span| {
            span.y + span.height == height && (span.x == 0 || span.x + span.width == width)
        }));
    }

    #[test]
    fn glass_and_dual_choose_their_own_corner_character() {
        let shape = TooltipShape::default();
        assert_eq!(TooltipOutline::default().cubic_k(shape), 0.552_284_749_8);
        assert_eq!(
            TooltipOutline {
                style: TooltipOutlineStyle::Glass,
                ..TooltipOutline::default()
            }
            .cubic_k(shape),
            DEFAULT_K
        );
    }

    #[test]
    fn zero_arrow_height_is_body_only() {
        let shape = TooltipShape {
            arrow_height: 0.0,
            ..TooltipShape::default()
        }
        .normalized();
        assert_eq!(shape.arrow_height_px(), 0);
        assert!(ArrowCurve::new(&shape, 120.0, 12.0).is_none());
    }

    #[test]
    fn shoulder_and_tip_share_one_flank_budget() {
        let shape = TooltipShape {
            arrow_height: 8.0,
            arrow_half: 6.3,
            shoulder: 32.0,
            tip_radius: 32.0,
            ..TooltipShape::default()
        }
        .normalized();
        let arrow = ArrowCurve::new(&shape, 120.0, 12.0).unwrap();
        let flank = arrow.half.hypot(shape.arrow_height);

        assert!(arrow.shoulder > 0.0);
        assert!(arrow.tip > flank * 0.85);
        assert!(arrow.tip > arrow.shoulder * 5.0);
        assert!(arrow.shoulder + arrow.tip <= flank * ARROW_FLANK_BUDGET + 1e-9);
        assert!(arrow.apex_height < shape.arrow_height * 0.55);
        assert!(arrow.tip_control > 0.0);
        assert!(arrow.ux <= 0.0 && arrow.uy > 0.0);
    }

    #[test]
    fn ordinary_rounding_values_are_not_rescaled() {
        let shape = TooltipShape::default().normalized();
        let arrow = ArrowCurve::new(&shape, 120.0, 12.0).unwrap();

        assert!((arrow.shoulder - DEFAULT_SHOULDER).abs() < 1e-9);
        assert!((arrow.tip - DEFAULT_TIP_RADIUS).abs() < 1e-9);
    }
}
