//! The dock's frosted background plate — a separate process so it gets its own
//! executable name (= KWin window class "surfboard-plate"), which better-blur-dx
//! force-blurs while the icon process ("surfboard") is excluded.
//!
//! It draws a translucent squircle and takes size, zone, and mode commands on
//! stdin from the main process. Exits on stdin EOF (parent gone).

use std::cell::{Cell, RefCell};
use std::io::BufRead;
use std::rc::Rc;
use std::time::Duration;

fn vis_debug_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SURFBOARD_VIS_DEBUG").is_some())
}

fn vis_debug(msg: &str) {
    if vis_debug_enabled() {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() % 100_000)
            .unwrap_or(0);
        eprintln!("[plate {ms}] {msg}");
    }
}

/// One line of the stacking handshake on stdout (main.rs reads them):
/// `PLATE_MAPPED` once a map of this surface has painted, `PLATE_UNMAPPED`
/// when gtk-layer-shell takes it down again.
fn announce(line: &str) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

use gtk4::prelude::*;
use gtk4::{gdk, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, Layer, LayerShell};

// gtk4-layer-shell interposes Wayland symbols and must be loaded before
// libwayland-client (which wayland-client's system backend links) or it
// cannot assign layer-surface roles. Linked here, not by build.rs, so the
// host binary links no GTK (docs/gtk-free-host.md).
#[link(name = "gtk4-layer-shell")]
extern "C" {}

#[path = "surfboard_plate/shape.rs"]
mod shape;
#[path = "surfboard_plate/wayland_mask.rs"]
mod wayland_mask;

const APP_ID: &str = "dock.surfboard.plate";
const EDGE_BLEED: i32 = 0;
const DEFAULT_WINDOW_MARGIN_BOTTOM: i32 = 8;
const UNMAPPED_SIZE: i32 = 1;
const STARTUP_PLATE_Y_OFFSET: i32 = 24;
const PLATE_WINDOW_CSS: &str = "window, window.background, window.csd, window.solid-csd { \
     background-color: transparent; background-image: none; \
     box-shadow: none; border: none; outline: none; border-radius: 0; }\n\
     decoration { background: transparent; border: none; box-shadow: none; \
     border-radius: 0; }";

enum Msg {
    /// width, height, snap. `snap` means the width is already a frame of the
    /// frontend's magnification ramp and must be applied as-is; the local ease
    /// below is for STEP changes only.
    Size(i32, i32, bool),
    Zone(i32),
    /// Dock float mode (ZPR-9): true = exact-size, flush, flat-bottom docked style.
    Mode(bool),
    Margin(i32),
    Reserve(bool),
    Hidden(bool),
    /// Frontend-clocked slide progress (0 = hidden rest, 1 = shown rest) and
    /// the icon layer's shared-path travel in px. Actively bouncing icons may
    /// add their own animated-overflow correction on a nested wrapper. Entering
    /// streamed mode suspends the local bottom ease.
    Slide(f64, f64),
    /// Enter streamed mode without moving: primes a slide so the state flip
    /// that follows cannot run local-ease frames before the stream arrives.
    SlideHold,
    /// Streamed slide over: land on bottom_target and resume local semantics.
    SlideDone,
    Animation(u32),
    Shape(shape::Shape),
    Style(PlateStyle),
    Outline(PlateOutline),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlateOutlineStyle {
    Dual,
    Glass,
}

impl PlateOutlineStyle {
    fn from_name(value: &str) -> Self {
        match value {
            "glass" => Self::Glass,
            _ => Self::Dual,
        }
    }
}

const DEFAULT_GLASS_OUTER_CENTER_STRENGTH: f64 = 0.45;
const DEFAULT_GLASS_OUTER_CORNER_REACH: f64 = 0.30;

#[derive(Clone, Copy)]
struct PlateOutline {
    style: PlateOutlineStyle,
    outer: (f64, f64, f64),
    inner: (f64, f64, f64),
    glass_deep_depth: f64,
    glass_deep_light: f64,
    glass_rim_depth: f64,
    glass_rim_light: f64,
    glass_outer_width: f64,
    glass_outer_opacity: f64,
    glass_outer_plus_darker: bool,
    glass_outer_center_strength: f64,
    glass_outer_corner_reach: f64,
}

impl Default for PlateOutline {
    fn default() -> Self {
        Self {
            style: PlateOutlineStyle::Dual,
            outer: (
                0x12 as f64 / 255.0,
                0x12 as f64 / 255.0,
                0x12 as f64 / 255.0,
            ),
            inner: (1.0, 1.0, 1.0),
            glass_deep_depth: 25.6,
            glass_deep_light: 0.065_568_627_450_980_39,
            glass_rim_depth: 2.4,
            glass_rim_light: 0.381_490_196_078_431_35,
            glass_outer_width: 1.0,
            glass_outer_opacity: 0.5,
            glass_outer_plus_darker: true,
            glass_outer_center_strength: DEFAULT_GLASS_OUTER_CENTER_STRENGTH,
            glass_outer_corner_reach: DEFAULT_GLASS_OUTER_CORNER_REACH,
        }
    }
}

impl PlateOutline {
    fn normalized(mut self) -> Self {
        self.outer = normalized_rgb(self.outer);
        self.inner = normalized_rgb(self.inner);
        self.glass_deep_depth = finite_clamped(self.glass_deep_depth, 25.6, 0.0, 64.0);
        self.glass_deep_light =
            finite_clamped(self.glass_deep_light, 0.065_568_627_450_980_39, 0.0, 1.0);
        self.glass_rim_depth = finite_clamped(self.glass_rim_depth, 2.4, 0.0, 12.0);
        self.glass_rim_light =
            finite_clamped(self.glass_rim_light, 0.381_490_196_078_431_35, 0.0, 1.0);
        self.glass_outer_width = finite_clamped(self.glass_outer_width, 1.0, 0.25, 3.0);
        self.glass_outer_opacity = finite_clamped(self.glass_outer_opacity, 0.5, 0.0, 1.0);
        self.glass_outer_center_strength = finite_clamped(
            self.glass_outer_center_strength,
            DEFAULT_GLASS_OUTER_CENTER_STRENGTH,
            0.0,
            1.0,
        );
        self.glass_outer_corner_reach = finite_clamped(
            self.glass_outer_corner_reach,
            DEFAULT_GLASS_OUTER_CORNER_REACH,
            0.0,
            1.0,
        );
        self
    }
}

fn finite_clamped(value: f64, fallback: f64, min: f64, max: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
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

    fn apply(&self, width: i32, height: i32, shape: &shape::Shape) {
        let spans = shape::region_spans(width, height, shape);
        let rectangles: Vec<_> = spans
            .iter()
            .map(|r| gtk4::cairo::RectangleInt::new(r.x, r.y, r.width, r.height))
            .collect();
        self.gdk_surface
            .set_input_region(&gtk4::cairo::Region::create_rectangles(&rectangles));
        // The blur region only bounds the effect's work: Better Blur shapes
        // the plate by its own alpha (the host publishes "alpha-threshold"),
        // which carves the exact edge but blurs nothing outside the region's
        // bounding box, so the region must reach the outermost painted
        // pixel. The squircle fallback ignores the region altogether.
        self.effect.apply(&spans);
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
    /// The in-flight bottom motion is a hide/reveal slide, which eases on the
    /// user-configured visibility duration; every other bottom motion (startup
    /// slide) keeps the fixed startup easing.
    visibility_motion: bool,
    /// Bottom motion is externally clocked (the frontend streams eased slide
    /// progress); the tick loop must not ease toward bottom_target while this
    /// holds. Cleared by SlideDone, or by the stale-stream fallbacks.
    slide_streamed: bool,
    last_slide_at: Option<std::time::Instant>,
}

fn resting_margin(docked: bool, floating_margin: i32) -> i32 {
    if docked {
        0
    } else {
        floating_margin
    }
}

/// KWin reserves `exclusive_zone + bottom_margin`. The frontend's raw zone is
/// expressed relative to the configured floating margin, so fold the active
/// style's margin deviation back into the zone. Docked now uses margin zero;
/// unlike the old offscreen extension, no radius compensation remains.
fn applied_zone(zone: i32, docked: bool, floating_margin: i32) -> i32 {
    zone + floating_margin - resting_margin(docked, floating_margin)
}

fn visibility_margin(hidden: bool, height: i32, docked: bool, floating_margin: i32) -> i32 {
    if hidden {
        -height - 2
    } else {
        resting_margin(docked, floating_margin)
    }
}

fn effective_zone(reserve_space: bool, zone: i32, docked: bool, floating_margin: i32) -> i32 {
    if reserve_space {
        applied_zone(zone, docked, floating_margin)
    } else {
        0
    }
}

fn draw_dual_outline(
    cr: &gtk4::cairo::Context,
    width: f64,
    height: f64,
    shape: &shape::Shape,
    outline: &PlateOutline,
) {
    shape::append_path(cr, width, height, 0.5, shape);
    cr.set_source_rgb(outline.outer.0, outline.outer.1, outline.outer.2);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    shape::append_path(cr, width, height, 1.5, shape);
    cr.set_source_rgba(outline.inner.0, outline.inner.1, outline.inner.2, 0.2);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

// Emulates Figma/Apple plus-lighter for the glass inset-shadow pairs. The
// compositor blends us src-over: screen = plate_premul + backdrop·(1−alpha).
// Adding light to the COLOR channels while leaving alpha untouched therefore
// lands as `screen + light` — true additive light against the real backdrop.
// Cairo sources can't express premultiplied pixels with color > alpha, so the
// light map is rendered to a scratch surface whose alpha bytes are then
// zeroed ("superluminant" premultiplied data), and ADD-composited: cairo ADD
// is aR = min(1, aA+aB), xaR = xaA + xaB, so with aA = 0 the plate's alpha is
// preserved and only color accumulates.
fn paint_plus_lighter_pairs(
    cr: &gtk4::cairo::Context,
    width: f64,
    height: f64,
    shape: &shape::Shape,
    inner_edge: f64,
    pairs: &[(f64, f64)],
) {
    let w = width.ceil() as i32;
    let h = height.ceil() as i32;
    if w <= 0 || h <= 0 {
        return;
    }
    let Ok(light) = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, w, h) else {
        return;
    };
    {
        let Ok(lcr) = gtk4::cairo::Context::new(&light) else {
            return;
        };
        for &(depth, amount) in pairs {
            if depth <= 0.0 || amount <= 0.0 {
                continue;
            }
            let _ = lcr.save();
            let _ = lcr.push_group();
            // Contour rings: an inset glow measured from the squircle edge,
            // so the falloff hugs the rounded corners instead of being a
            // straight vertical ramp clipped by the shape.
            let steps = depth.ceil().max(1.0) as usize;
            let step = depth / steps as f64;
            for i in 0..steps {
                let inset = inner_edge + i as f64 * step;
                let alpha = amount * (1.0 - i as f64 / steps as f64);
                shape::append_path(&lcr, width, height, inset, shape);
                lcr.set_source_rgba(1.0, 1.0, 1.0, alpha);
                lcr.set_line_width(step + 0.5);
                let _ = lcr.stroke();
            }
            // The Figma shadows are top/bottom only (negative spread pulls
            // them off the sides). Taper from the very edge like a gradient
            // stroke: full at y=0, gone just past the corner arc — holding
            // strength through the arc reads as a constant stroke that dies
            // abruptly, because the arc spans nearly the whole plate side.
            let fade = ((inner_edge + (shape.radius * 0.5) + depth) / height).clamp(0.0, 0.5);
            let mask = gtk4::cairo::LinearGradient::new(0.0, 0.0, 0.0, height);
            mask.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 1.0);
            mask.add_color_stop_rgba(fade, 1.0, 1.0, 1.0, 0.0);
            if !shape.flat_bottom {
                // The flush plate has no visible lower contour. Retaining the
                // rounded plate's bottom light band would create a false glow
                // exactly where the removed offscreen extension used to be.
                mask.add_color_stop_rgba(1.0 - fade, 1.0, 1.0, 1.0, 0.0);
                mask.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 1.0);
            }
            lcr.set_operator(gtk4::cairo::Operator::DestIn);
            let _ = lcr.set_source(&mask);
            let _ = lcr.paint();
            let _ = lcr.pop_group_to_source();
            lcr.set_operator(gtk4::cairo::Operator::Add);
            let _ = lcr.paint();
            let _ = lcr.restore();
        }
    }
    let mut light = light;
    if let Ok(mut data) = light.data() {
        for px in data.chunks_exact_mut(4) {
            // ARgb32 is one native-endian u32 per pixel; clear the alpha byte.
            let v = u32::from_ne_bytes([px[0], px[1], px[2], px[3]]) & 0x00FF_FFFF;
            px.copy_from_slice(&v.to_ne_bytes());
        }
    }

    let _ = cr.save();
    // Never let superluminant RGB occupy the dark ring or the fractional
    // plate fringe. Its outer boundary is the dark stroke's inner edge.
    shape::append_path(cr, width, height, inner_edge, shape);
    cr.clip();
    cr.set_operator(gtk4::cairo::Operator::Add);
    let _ = cr.set_source_surface(&light, 0.0, 0.0);
    let _ = cr.paint();
    let _ = cr.restore();
}

fn draw_glass_outline(
    cr: &gtk4::cairo::Context,
    width: f64,
    height: f64,
    shape: &shape::Shape,
    outline: &PlateOutline,
) {
    // Figma "Glass Effect" layer (node 4355:7962), two opposing inset-shadow
    // pairs, all four PLUS LIGHTER (confirmed in the effects panel; copy-as-
    // CSS drops blend modes). Nothing here darkens: the layer is purely added
    // light — a soft #161616 bloom and a crisp #808080 rim, top and bottom.
    // In each shadow, offset and negative spread cancel, so the shadow edge
    // sits exactly on the border with the blur fading inward — a Gaussian is
    // at half strength on its edge, so the added light at the edge is
    // shadow_color · 0.5. Negative spread also pulls the shadow off the
    // left/right sides, so there is no side component to draw.
    //
    // Persisted defaults below are the current effective, tuned values. The
    // two pairs' depths and edge-light levels are independently editable.
    let inner_edge = glass_inner_effect_edge(outline.glass_outer_width);
    paint_plus_lighter_pairs(
        cr,
        width,
        height,
        shape,
        inner_edge,
        &[
            (outline.glass_deep_depth, outline.glass_deep_light),
            (outline.glass_rim_depth, outline.glass_rim_light),
        ],
    );

    if outline.glass_outer_plus_darker {
        paint_plus_darker_outer_ring(cr, width, height, shape, outline);
    } else {
        paint_legacy_outer_ring(cr, width, height, shape, outline);
    }
}

/// A black source makes Apple's plus-darker equation reduce to black at full
/// coverage. OVER at partial coverage therefore interpolates to the same
/// result while darkening the plate tint and highlight already on the surface.
fn paint_plus_darker_outer_ring(
    cr: &gtk4::cairo::Context,
    width: f64,
    height: f64,
    shape: &shape::Shape,
    outline: &PlateOutline,
) {
    if width <= 0.0 || outline.glass_outer_opacity <= 0.0 {
        return;
    }

    let path_radius = shape
        .radius
        .min(((width - outline.glass_outer_width * 2.0) / 2.0).max(0.0))
        .min(((height - outline.glass_outer_width * 2.0) / 2.0).max(0.0));
    let side_stop = ((path_radius * outline.glass_outer_corner_reach
        + outline.glass_outer_width)
        / width)
        .clamp(0.005, 0.25);
    let center_opacity =
        outline.glass_outer_opacity * outline.glass_outer_center_strength;
    let darken = gtk4::cairo::LinearGradient::new(0.0, 0.0, width, 0.0);
    darken.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, outline.glass_outer_opacity);
    darken.add_color_stop_rgba(side_stop, 0.0, 0.0, 0.0, center_opacity);
    darken.add_color_stop_rgba(1.0 - side_stop, 0.0, 0.0, 0.0, center_opacity);
    darken.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, outline.glass_outer_opacity);

    let _ = cr.save();
    cr.set_operator(gtk4::cairo::Operator::Over);
    shape::append_path(cr, width, height, outline.glass_outer_width, shape);
    let _ = cr.set_source(&darken);
    cr.set_line_width(outline.glass_outer_width);
    let _ = cr.stroke();
    let _ = cr.restore();
}

/// The original glass edge was one uniform source-replaced black ring.
fn paint_legacy_outer_ring(
    cr: &gtk4::cairo::Context,
    width: f64,
    height: f64,
    shape: &shape::Shape,
    outline: &PlateOutline,
) {
    let _ = cr.save();
    cr.set_operator(gtk4::cairo::Operator::Source);
    shape::append_path(cr, width, height, outline.glass_outer_width, shape);
    cr.set_source_rgba(0.0, 0.0, 0.0, outline.glass_outer_opacity);
    cr.set_line_width(outline.glass_outer_width);
    let _ = cr.stroke();
    let _ = cr.restore();
}

fn glass_inner_effect_edge(outer_width: f64) -> f64 {
    // The dark ring path is inset by its stroke width, so its inner edge is
    // the path inset plus half the stroke. Keep the additive layer inside the
    // plate fill as well when a sub-pixel dark width is selected.
    (outer_width + outer_width / 2.0).max(0.5)
}

/// Same purpose as the host's marker: this helper is built by the same cargo invocation
/// but lands in a different tree per profile, and a `cargo build` leaves the release copy
/// untouched. Printed at startup so the dock's log shows which plate is actually running.
fn build_marker() -> String {
    let built = std::env::current_exe()
        .and_then(|path| path.metadata())
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|since| glib::DateTime::from_unix_local(since.as_secs() as i64).ok())
        .and_then(|stamp| stamp.format("%m-%d %H:%M:%S").ok())
        .map(|formatted| formatted.to_string())
        .unwrap_or_else(|| "unknown".into());
    format!(
        "profile={} built={built}",
        if cfg!(debug_assertions) { "debug" } else { "release" },
    )
}

fn main() -> glib::ExitCode {
    eprintln!("[plate] {}", build_marker());
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build);
    app.run()
}

fn build(app: &Application) {
    let plate_shape = Rc::new(RefCell::new(shape::Shape::default()));
    let plate_style = Rc::new(RefCell::new(PlateStyle::default()));
    let plate_outline = Rc::new(RefCell::new(PlateOutline::default()));
    let provider = gtk4::CssProvider::new();
    // GTK themes may round the toplevel node even when its background and
    // border are transparent (Breeze uses 5px for `window.csd`). GTK then
    // clips the DrawingArea snapshot, independently of our Cairo path and the
    // compositor blur mask. Keep the helper surface rectangular and let the
    // canonical plate geometry own every visible corner.
    provider.load_from_string(PLATE_WINDOW_CSS);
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
    // The dock surface shares this Top layer; KWin stacks same-layer surfaces by
    // map order, so it maps only after this plate does, via a readiness handshake
    // (see main.rs).
    window.set_layer(Layer::Top);
    window.set_anchor(Edge::Bottom, true);
    window.set_margin(
        Edge::Bottom,
        DEFAULT_WINDOW_MARGIN_BOTTOM - STARTUP_PLATE_Y_OFFSET,
    );
    window.set_exclusive_zone(60);
    // WindowType::Dock — the effects survival bit; see create_edge_trigger in main.rs.
    window.set_namespace(Some("dock"));

    let plate_canvas = gtk4::DrawingArea::new();
    // Set by the canvas's first paint; see the PLATE_MAPPED handshake.
    let plate_painted = Rc::new(Cell::new(false));
    plate_canvas.set_hexpand(true);
    plate_canvas.set_vexpand(true);
    {
        let plate_shape = plate_shape.clone();
        let plate_style = plate_style.clone();
        let plate_outline = plate_outline.clone();
        // Draw-rate probe for the plate canvas. It counts GTK draw callbacks, not
        // compositor presentations; paired with the tick probe it still exposes a
        // plate that is not being repainted at the requested cadence.
        let paint_window: Cell<(std::time::Instant, u32)> =
            Cell::new((std::time::Instant::now(), 0));
        // Cost of the draw itself, separate from how often it runs: a 1262x88 glass
        // outline is substantial Cairo work, so an over-budget draw is a candidate for
        // a delayed buffer submission.
        let paint_cost: Cell<(f64, f64, u32)> = Cell::new((0.0, 0.0, 0)); // (sum ms, max ms, n)
        let plate_painted = plate_painted.clone();
        plate_canvas.set_draw_func(move |_, cr, width, height| {
            plate_painted.set(true);
            let paint_started = vis_debug_enabled().then(std::time::Instant::now);
            if vis_debug_enabled() {
                let (start, painted) = paint_window.get();
                let elapsed = start.elapsed();
                if elapsed.as_millis() >= 1000 {
                    if painted > 2 {
                        let (sum, max, n) = paint_cost.replace((0.0, 0.0, 0));
                        vis_debug(&format!(
                            "paints {:.1}Hz ({painted} in {:.2}s) draw avg={:.1}ms max={max:.1}ms",
                            painted as f64 / elapsed.as_secs_f64(),
                            elapsed.as_secs_f64(),
                            if n > 0 { sum / n as f64 } else { 0.0 },
                        ));
                    }
                    paint_window.set((std::time::Instant::now(), 1));
                } else {
                    paint_window.set((start, painted + 1));
                }
            }
            cr.set_antialias(gtk4::cairo::Antialias::Best);
            let shape = plate_shape.borrow();
            let style = plate_style.borrow();
            let outline = plate_outline.borrow();

            shape::append_path(cr, width as f64, height as f64, 0.5, &shape);
            cr.set_source_rgba(style.red, style.green, style.blue, style.opacity);
            let _ = cr.fill();

            match outline.style {
                PlateOutlineStyle::Dual => {
                    draw_dual_outline(cr, width as f64, height as f64, &shape, &outline)
                }
                PlateOutlineStyle::Glass => {
                    draw_glass_outline(cr, width as f64, height as f64, &shape, &outline)
                }
            }
            if let Some(started) = paint_started {
                let elapsed = started.elapsed().as_secs_f64() * 1000.0;
                let (sum, max, n) = paint_cost.get();
                paint_cost.set((sum + elapsed, max.max(elapsed), n + 1));
            }
        });
    }
    // The compositor blur region rides on the content under GTK 4.24
    // (wayland_mask::BlurRegion).
    window.set_child(Some(&wayland_mask::BlurRegion::new(&plate_canvas)));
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
        visibility_motion: false,
        slide_streamed: false,
        last_slide_at: None,
    }));
    let visibility_animation_ms = Rc::new(Cell::new(220u32));
    // Mirror of the message loop's `hidden`, readable from the tick callback (probe).
    let hidden_flag = Rc::new(Cell::new(false));
    // Wall time of the last frame-clock tick, so the watchdog below can distinguish a
    // settled animation from one whose frame-clock callbacks stopped mid-slide.
    let last_tick: Rc<Cell<Option<std::time::Instant>>> = Rc::new(Cell::new(None));
    // Push a size to the surface. Deliberately does NOT touch `size`, so it can be
    // called from inside the tick (which holds that borrow) and from a snapped
    // Msg::Size that wants the frame now rather than at the next tick.
    let apply_size: Rc<dyn Fn((i32, i32))> = {
        let window = window.clone();
        let plate_canvas = plate_canvas.clone();
        let plate_mask = plate_mask.clone();
        let plate_shape = plate_shape.clone();
        let rate = Cell::new((0i64, 0u32)); // (window start us, size applications)
        Rc::new(move |next: (i32, i32)| {
            // Requested size applications per second. This covers snapped magnification
            // updates that bypass the animation tick; it does not confirm buffer commits
            // or presentations.
            if vis_debug_enabled() {
                let now_us = glib::monotonic_time();
                let (start, applies) = rate.get();
                if start == 0 {
                    rate.set((now_us, 1));
                } else if now_us - start >= 1_000_000 {
                    vis_debug(&format!(
                        "{:.0} size applies/s",
                        (applies + 1) as f64 * 1_000_000.0 / (now_us - start) as f64,
                    ));
                    rate.set((0, 0));
                } else {
                    rate.set((start, applies + 1));
                }
            }
            window.set_size_request((next.0 + EDGE_BLEED * 2).max(1), next.1.max(1));
            plate_canvas.queue_draw();
            if let Some(mask) = plate_mask.borrow().as_ref() {
                mask.apply(
                    next.0 + EDGE_BLEED * 2,
                    next.1,
                    &plate_shape.borrow(),
                );
            }
        })
    };
    // The eased motions (a step resize, the hide/reveal slide) run on the frame clock,
    // installed on demand and torn down the moment they settle. It used to be permanently
    // installed, which kept the surface requesting frames forever — 61 wakeups a second
    // doing nothing, measurably (`0 resizes` every second in the debug line). Magnified
    // frames do not need it at all: those are applied on receipt, and GTK schedules the
    // paint from the queue_draw, so suspending costs the animation nothing.
    let anim_running = Rc::new(Cell::new(false));
    let start_anim: Rc<dyn Fn()> = {
        let window = window.clone();
        let size = size.clone();
        let apply_size = apply_size.clone();
        let visibility_animation_ms = visibility_animation_ms.clone();
        let last_tick = last_tick.clone();
        let anim_running = anim_running.clone();
        let slide_canvas = plate_canvas.clone();
        let hidden_probe = hidden_flag.clone();
        Rc::new(move || {
        if anim_running.replace(true) {
            return; // already ticking
        }
        let size = size.clone();
        let apply_size = apply_size.clone();
        let visibility_animation_ms = visibility_animation_ms.clone();
        let last_tick = last_tick.clone();
        let anim_running = anim_running.clone();
        let slide_canvas = slide_canvas.clone();
        let hidden_probe = hidden_probe.clone();
        // Drive eased motion from GTK's frame clock rather than the old fixed 16ms
        // timeout. On the measured 120Hz setup this lets the plate receive roughly one
        // update per display interval. The separate webview has its own scheduling, so
        // this does not guarantee cross-surface phase alignment.
        //
        // The easings below were per-tick constants, which only meant a fixed duration
        // while the tick rate was fixed. They are time constants now, evaluated against
        // the real interval, so the calibrated feel survives any refresh rate.
        let last_frame_us = Cell::new(0i64);
        let last_tick = last_tick.clone();
        // Under SURFBOARD_VIS_DEBUG, report GTK frame-clock ticks and resize steps. This
        // measures callback cadence, not compositor presentation timestamps.
        let rate_window = Cell::new((0i64, 0u32, 0u32)); // (window start us, ticks, resizes)
        // A hide/reveal slide is about 220ms, so it usually does not reach the 1s window
        // above and its rate went unmeasured. This one closes over the animation itself:
        // first and last tick, plus what GDK believes the surface's output is.
        let anim_probe = Cell::new((0i64, 0u32, 0i64)); // (first tick us, ticks, last tick us)
        let anim_steps = Cell::new((0u32, 0u32)); // (margin applies, width applies)
        window.add_tick_callback(move |window, clock| {
            last_tick.set(Some(std::time::Instant::now()));
            // Per-16ms decay factors this was tuned with, as time constants:
            //   0.42/16ms -> 29.4ms, 0.22/16ms -> 64.4ms  (tau = -dt / ln(1 - factor))
            const EASE_TAU_MS: f64 = 29.4;
            const Y_EASE_TAU_MS: f64 = 64.4;
            const SNAP: f64 = 0.7;
            // The bottom margin is integer-quantized; a sub-pixel tail only
            // shows up as a single late 1px hop after the visible settle.
            const Y_SNAP: f64 = 1.0;

            let now_us = clock.frame_time();
            let prev_us = last_frame_us.replace(now_us);
            // First tick has no interval; clamp long gaps (an unpresented surface
            // resuming) so a stalled animation resumes instead of jumping.
            let dt_ms = if prev_us == 0 {
                0.0
            } else {
                (((now_us - prev_us) as f64) / 1000.0).clamp(0.0, 64.0)
            };
            let decay = |tau_ms: f64| {
                if dt_ms <= 0.0 {
                    0.0
                } else {
                    1.0 - (-dt_ms / tau_ms).exp()
                }
            };

            let mut s = size.borrow_mut();
            // Exponential decay reaching ~99.9% of the way in `duration` ms —
            // tight enough that the last pixel lands inside the animation
            // window instead of trailing it.
            let y_ease = if !s.visibility_motion {
                decay(Y_EASE_TAU_MS)
            } else {
                match visibility_animation_ms.get() {
                    0 => 1.0,
                    duration if dt_ms <= 0.0 => {
                        let _ = duration;
                        0.0
                    }
                    duration => 1.0 - 0.001f64.powf(dt_ms / duration as f64),
                }
            };
            let dx = s.target.0 - s.current.0;
            if dx.abs() < SNAP {
                s.current.0 = s.target.0;
            } else {
                s.current.0 += dx * decay(EASE_TAU_MS);
            }
            // Height changes are rare and visually read as a plate pop; keep
            // resize animation horizontal so startup is a clean width reveal.
            s.current.1 = s.target.1;
            let dy = s.bottom_target - s.bottom_current;
            if s.slide_streamed
                && s.last_slide_at
                    .is_none_or(|at| at.elapsed() > std::time::Duration::from_millis(200))
            {
                // The stream died mid-slide (dead or starved frontend): resume
                // the local visibility ease from wherever it left us.
                vis_debug("slide stream stale -> local ease");
                s.slide_streamed = false;
                s.last_slide_at = None;
            }
            if !s.slide_streamed {
                if dy.abs() < Y_SNAP {
                    s.bottom_current = s.bottom_target;
                } else {
                    s.bottom_current += dy * y_ease;
                }
            }

            let next = (s.current.0.round() as i32, s.current.1.round() as i32);
            let resized = next != s.applied;
            if resized {
                if hidden_probe.get() {
                    vis_debug(&format!("hidden width landed: surface -> {}", next.0));
                }
                apply_size(next);
                s.applied = next;
                let (margins, widths) = anim_steps.get();
                anim_steps.set((margins, widths + 1));
            }
            {
                let (start, ticks, resizes) = rate_window.get();
                let (start, ticks, resizes) = if start == 0 {
                    (now_us, 1, u32::from(resized))
                } else {
                    (start, ticks + 1, resizes + u32::from(resized))
                };
                if now_us - start >= 1_000_000 {
                    // GDK's monitor association and reported refresh interval. These are
                    // useful scheduling clues, but neither is proof of presentation rate.
                    let monitor = window
                        .surface()
                        .and_then(|surface| {
                            surface
                                .display()
                                .monitor_at_surface(&surface)
                                .map(|m| m.refresh_rate())
                        })
                        .unwrap_or(-1);
                    let interval = clock
                        .current_timings()
                        .map(|t| t.refresh_interval())
                        .unwrap_or(0);
                    vis_debug(&format!(
                        "frame clock {:.1}Hz over {:.2}s ({ticks} ticks, {resizes} resizes) \
                         monitor={:.1}Hz gdk_interval={}us",
                        ticks as f64 * 1_000_000.0 / (now_us - start) as f64,
                        (now_us - start) as f64 / 1_000_000.0,
                        monitor as f64 / 1000.0,
                        interval,
                    ));
                    rate_window.set((0, 0, 0));
                } else {
                    rate_window.set((start, ticks, resizes));
                }
            }
            let next_bottom = s.bottom_current.round() as i32;
            if next_bottom != s.bottom_applied {
                vis_debug(&format!(
                    "margin {} -> {next_bottom} (target {})",
                    s.bottom_applied, s.bottom_target
                ));
                window.set_margin(Edge::Bottom, next_bottom);
                // Changing a layer-shell margin moves the surface but does not dirty this
                // child. Queueing the canvas produced 120Hz frame-clock ticks in the
                // measured setup; without it the slide stayed near 60Hz. This deliberately
                // trades a measured ~1.7ms Cairo draw per step for that scheduling result.
                // NOTE: this must be the CANVAS, not the window — GTK caches render nodes
                // per widget, so invalidating the window alone reuses the child's paint
                // (same trap as the edge strip's input region in the host).
                slide_canvas.queue_draw();
                s.bottom_applied = next_bottom;
                let (margins, widths) = anim_steps.get();
                anim_steps.set((margins + 1, widths));
            }

            {
                let (first, ticks, _) = anim_probe.get();
                anim_probe.set((if first == 0 { now_us } else { first }, ticks + 1, now_us));
            }
            // Settled: stop asking for frames. Any later target change re-installs us.
            if s.current.0 == s.target.0 && s.bottom_current == s.bottom_target {
                let (first, ticks, last) = anim_probe.replace((0, 0, 0));
                let (margin_steps, width_steps) = anim_steps.replace((0, 0));
                if ticks > 1 {
                    let span_ms = (last - first) as f64 / 1000.0;
                    let monitor = window
                        .surface()
                        .and_then(|surface| {
                            surface
                                .display()
                                .monitor_at_surface(&surface)
                                .map(|m| m.refresh_rate())
                        })
                        .unwrap_or(-1);
                    let interval = clock
                        .current_timings()
                        .map(|t| t.refresh_interval())
                        .unwrap_or(0);
                    vis_debug(&format!(
                        "anim done: {ticks} ticks over {span_ms:.1}ms = {:.1}Hz \
                         bottom={} margins={margin_steps} widths={width_steps} \
                         (monitor={:.1}Hz gdk_interval={interval}us)",
                        (ticks - 1) as f64 * 1000.0 / span_ms.max(0.001),
                        s.bottom_target,
                        monitor as f64 / 1000.0,
                    ));
                }
                anim_running.set(false);
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        })
    };
    // Frame-clock callbacks may stop while this layer surface is not being updated. The
    // width is safe (Msg::Size lands it directly while hidden), but a bottom slide could
    // otherwise remain half-finished. The timer snaps only a genuinely stalled tail.
    {
        let size = size.clone();
        let last_tick = last_tick.clone();
        glib::timeout_add_local(Duration::from_millis(250), move || {
            let mut s = size.borrow_mut();
            let stalled = last_tick
                .get()
                .is_none_or(|at| at.elapsed() > Duration::from_millis(200));
            if s.slide_streamed
                && s.last_slide_at
                    .is_none_or(|at| at.elapsed() > Duration::from_millis(200))
            {
                vis_debug("slide stream stale (timer) -> local ease");
                s.slide_streamed = false;
                s.last_slide_at = None;
            }
            if !s.slide_streamed && stalled && (s.bottom_target - s.bottom_current).abs() >= 1.0 {
                s.bottom_current = s.bottom_target;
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
                    // Absent on older senders: no flag means "ease", the prior behaviour.
                    let snap = it.next() == Some("1");
                    if let (Some(w), Some(h)) = (w, h) {
                        let _ = tx.send_blocking(Msg::Size(w, h, snap));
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
                Some("reserve") => {
                    let _ = tx.send_blocking(Msg::Reserve(it.next() != Some("0")));
                }
                Some("hidden") => {
                    let _ = tx.send_blocking(Msg::Hidden(it.next() != Some("0")));
                }
                Some("slide") => {
                    if let Some(p) = it.next().and_then(|s| s.parse().ok()) {
                        let travel = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                        let _ = tx.send_blocking(Msg::Slide(p, travel));
                    }
                }
                Some("slidehold") => {
                    let _ = tx.send_blocking(Msg::SlideHold);
                }
                Some("slidedone") => {
                    let _ = tx.send_blocking(Msg::SlideDone);
                }
                Some("animation") => {
                    if let Some(duration) = it.next().and_then(|s| s.parse().ok()) {
                        let _ = tx.send_blocking(Msg::Animation(duration));
                    }
                }
                Some("shape") => {
                    let radius = it.next().and_then(|s| s.parse().ok());
                    let k = it.next().and_then(|s| s.parse().ok());
                    if let (Some(radius), Some(k)) = (radius, k) {
                        // Dock mode owns flat_bottom; the receiver preserves it.
                        let _ = tx.send_blocking(Msg::Shape(
                            shape::Shape {
                                radius,
                                k,
                                flat_bottom: false,
                            }
                            .normalized(),
                        ));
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
                Some("outline") => {
                    let style = it.next().map(PlateOutlineStyle::from_name);
                    let outer_red = it.next().and_then(|s| s.parse().ok());
                    let outer_green = it.next().and_then(|s| s.parse().ok());
                    let outer_blue = it.next().and_then(|s| s.parse().ok());
                    let inner_red = it.next().and_then(|s| s.parse().ok());
                    let inner_green = it.next().and_then(|s| s.parse().ok());
                    let inner_blue = it.next().and_then(|s| s.parse().ok());
                    let glass_deep_depth = it.next().and_then(|s| s.parse().ok());
                    let glass_deep_light = it.next().and_then(|s| s.parse().ok());
                    let glass_rim_depth = it.next().and_then(|s| s.parse().ok());
                    let glass_rim_light = it.next().and_then(|s| s.parse().ok());
                    let glass_outer_width = it.next().and_then(|s| s.parse().ok());
                    let glass_outer_opacity = it.next().and_then(|s| s.parse().ok());
                    let outline_defaults = PlateOutline::default();
                    let glass_outer_plus_darker = it
                        .next()
                        .and_then(|value| value.parse::<u8>().ok())
                        .map(|value| value != 0)
                        .unwrap_or(outline_defaults.glass_outer_plus_darker);
                    let glass_outer_center_strength = it
                        .next()
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(outline_defaults.glass_outer_center_strength);
                    let glass_outer_corner_reach = it
                        .next()
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(outline_defaults.glass_outer_corner_reach);
                    if let (
                        Some(style),
                        Some(outer_red),
                        Some(outer_green),
                        Some(outer_blue),
                        Some(inner_red),
                        Some(inner_green),
                        Some(inner_blue),
                        Some(glass_deep_depth),
                        Some(glass_deep_light),
                        Some(glass_rim_depth),
                        Some(glass_rim_light),
                        Some(glass_outer_width),
                        Some(glass_outer_opacity),
                    ) = (
                        style,
                        outer_red,
                        outer_green,
                        outer_blue,
                        inner_red,
                        inner_green,
                        inner_blue,
                        glass_deep_depth,
                        glass_deep_light,
                        glass_rim_depth,
                        glass_rim_light,
                        glass_outer_width,
                        glass_outer_opacity,
                    ) {
                        let _ = tx.send_blocking(Msg::Outline(
                            PlateOutline {
                                style,
                                outer: (outer_red, outer_green, outer_blue),
                                inner: (inner_red, inner_green, inner_blue),
                                glass_deep_depth,
                                glass_deep_light,
                                glass_rim_depth,
                                glass_rim_light,
                                glass_outer_width,
                                glass_outer_opacity,
                                glass_outer_plus_darker,
                                glass_outer_center_strength,
                                glass_outer_corner_reach,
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

    // Re-maps (2026-11-13). When an output goes away (a VT switch, a monitor
    // unplugged or disabled) KWin destroys the layer surfaces on it, and
    // gtk-layer-shell maps this window again by itself. KWin stacks same-layer
    // surfaces by map order, so the re-mapped plate covers the dock surface's
    // icons, and a dock surface that lost its own surface waits for the plate.
    // Every re-map is announced as the first map is (PLATE_MAPPED once the new
    // surface has painted) and the host re-maps the icons above it. The first
    // map is announced from Msg::Size below, which also creates the mask.
    {
        let maps = Rc::new(Cell::new(0u32));
        {
            let maps = maps.clone();
            window.connect_unmap(move |_| {
                if maps.get() > 0 {
                    eprintln!("[plate] surface unmapped");
                    announce("PLATE_UNMAPPED");
                }
            });
        }
        let plate_canvas = plate_canvas.clone();
        let plate_mask = plate_mask.clone();
        let plate_painted = plate_painted.clone();
        let plate_shape = plate_shape.clone();
        let size = size.clone();
        window.connect_map(move |window| {
            let n = maps.get() + 1;
            maps.set(n);
            if n == 1 {
                return;
            }
            eprintln!("[plate] surface re-mapped ({n})");
            plate_painted.set(false);
            plate_canvas.queue_draw();
            let plate_mask = plate_mask.clone();
            let plate_painted = plate_painted.clone();
            let plate_shape = plate_shape.clone();
            let size = size.clone();
            let first_tick = Cell::new(true);
            window.add_tick_callback(move |window, _| {
                if first_tick.replace(false) {
                    // The mask's input region and effect objects belong to
                    // the surface that was mapped before; build them again on
                    // this one, as the first map does.
                    let current = window.surface();
                    let same = plate_mask
                        .borrow()
                        .as_ref()
                        .is_some_and(|mask| current.as_ref() == Some(&mask.gdk_surface));
                    eprintln!("[plate] mask rebuilt (same GdkSurface: {same})");
                    plate_mask.borrow_mut().take();
                    *plate_mask.borrow_mut() = PlateMask::new(window);
                    if let Some(mask) = plate_mask.borrow().as_ref() {
                        let applied = size.borrow().applied;
                        mask.apply(applied.0 + EDGE_BLEED * 2, applied.1, &plate_shape.borrow());
                        window.queue_draw();
                    }
                }
                if !plate_painted.get() {
                    return glib::ControlFlow::Continue;
                }
                announce("PLATE_MAPPED");
                glib::ControlFlow::Break
            });
        });
    }

    let app = app.clone();
    glib::spawn_future_local(async move {
        let mut current_zone = 60;
        let mut plate_presented = false;
        // ZPR-9 float mode. Docked uses the frontend's exact logical size at
        // margin zero and squares the canonical shape's bottom corners. The old
        // +radius height/-radius margin extension let compositor blur sample
        // offscreen black and darken the visible edge.
        let mut docked = false;
        let mut floating_margin = DEFAULT_WINDOW_MARGIN_BOTTOM;
        let mut last_h = UNMAPPED_SIZE;
        let mut reserve_space = true;
        let mut hidden = false;
        // KWin's reserved boundary is `exclusive_zone + bottom_margin`.
        // Compensate docked's zero margin in the zone so windows and zero-zone
        // helper surfaces stay at the same effective boundary. ZPR-9.
        while let Ok(msg) = rx.recv().await {
            match msg {
                Msg::Size(w, h, snap) => {
                    last_h = h.max(1);
                    let next = (w.max(1), last_h);
                    if !plate_presented {
                        // A hidden cold start (dodge under a maximized window,
                        // auto-hide) must map directly off-screen — presenting
                        // at the startup-slide position and animating down
                        // would flash the plate's top edge.
                        let start_margin = if hidden {
                            visibility_margin(hidden, last_h, docked, floating_margin)
                        } else {
                            resting_margin(docked, floating_margin) - STARTUP_PLATE_Y_OFFSET
                        };
                        {
                            let mut s = size.borrow_mut();
                            s.current = (next.0 as f64, next.1 as f64);
                            s.target = s.current;
                            s.applied = next;
                            s.bottom_current = start_margin as f64;
                            s.bottom_target =
                                visibility_margin(hidden, last_h, docked, floating_margin) as f64;
                            s.bottom_applied = start_margin;
                            s.startup_slide_started = true;
                        }
                        window.set_size_request((next.0 + EDGE_BLEED * 2).max(1), next.1.max(1));
                        plate_canvas.queue_draw();
                        window.set_margin(Edge::Bottom, start_margin);
                        vis_debug(&format!(
                            "present start_margin={start_margin} hidden={hidden} h={}",
                            next.1
                        ));
                        window.present();
                        plate_presented = true;
                        // Tell the host our surface is up so the dock surface
                        // can map above us (ZPR-25), once KWin has
                        // really stacked it. A tick runs before its frame
                        // paints, so the first one is too early: a slow first
                        // paint (a busy login) let the icons map first and left
                        // the plate over them for good. GTK holds the
                        // frame after a commit until KWin's frame callback, so
                        // the first tick after the canvas painted is safe.
                        let plate_mask = plate_mask.clone();
                        let plate_painted = plate_painted.clone();
                        let initial_shape = *plate_shape.borrow();
                        let first_tick = Cell::new(true);
                        window.add_tick_callback(move |window, _| {
                            if first_tick.replace(false) {
                                if let Some(mask) = PlateMask::new(window) {
                                    mask.apply(
                                        next.0 + EDGE_BLEED * 2,
                                        next.1,
                                        &initial_shape,
                                    );
                                    *plate_mask.borrow_mut() = Some(mask);
                                    // ext_background_effect_v1 applies on the next
                                    // wl_surface commit; let GTK own that commit.
                                    window.queue_draw();
                                }
                            }
                            if !plate_painted.get() {
                                return glib::ControlFlow::Continue;
                            }
                            announce("PLATE_MAPPED");
                            glib::ControlFlow::Break
                        });
                    } else {
                        let mut s = size.borrow_mut();
                        s.target = (next.0 as f64, next.1 as f64);
                        if hidden || snap {
                            // Off-screen, the width ease only delays the next
                            // reveal's settled look; land instantly. Same for a
                            // magnification frame, which is already eased — see Msg::Size.
                            s.current = s.target;
                        }
                        if (snap || hidden) && s.applied != next {
                            // Apply here rather than waiting for the next tick. The value
                            // is final, and a frame spent waiting is a frame of the
                            // magnification the plate spends narrower than the icons —
                            // visible as the outer icons reaching the pill's edge.
                            //
                            // `hidden` matters for a different reason: off screen this
                            // surface is barely presented (~20Hz, measured), so the tick
                            // that would otherwise land the width may be hundreds of ms
                            // away. Landing only the MODEL there leaves the surface at its
                            // pre-hide width, and the next reveal slides up at that stale
                            // width before snapping to the real one — the plate arriving
                            // already expanded while the icons zoom correctly.
                            apply_size(next);
                            s.applied = next;
                        }
                    }
                }
                Msg::Zone(z) => {
                    // keep current_zone as the RAW frontend value (the tooltip's
                    // placement subtracts it); apply the margin-compensated zone.
                    current_zone = z;
                    window.set_exclusive_zone(effective_zone(
                        reserve_space,
                        z,
                        docked,
                        floating_margin,
                    ));
                }
                Msg::Mode(d) => {
                    docked = d;
                    plate_shape.borrow_mut().flat_bottom = d;
                    // the compensation depends on the (now-changed) margin, so reapply
                    window.set_exclusive_zone(effective_zone(
                        reserve_space,
                        current_zone,
                        docked,
                        floating_margin,
                    ));
                    if plate_presented {
                        // Snap (don't ease) so the plate stays aligned with the icon
                        // row, which repositions instantly on the frontend. Surface
                        // height is mode-independent; only the resting margin changes.
                        let mut s = size.borrow_mut();
                        s.bottom_target =
                            visibility_margin(hidden, last_h, docked, floating_margin) as f64;
                        if !s.slide_streamed {
                            s.bottom_current = s.bottom_target;
                        }
                        // Size no longer changes on a mode switch, so explicitly
                        // refresh every region consumer of the canonical shape.
                        if let Some(mask) = plate_mask.borrow().as_ref() {
                            mask.apply(
                                s.applied.0 + EDGE_BLEED * 2,
                                s.applied.1,
                                &plate_shape.borrow(),
                            );
                        }
                    }
                    // Both the protocol mask and margin are committed with a
                    // surface update; guarantee one even at a constant size.
                    plate_canvas.queue_draw();
                }
                Msg::Margin(margin) => {
                    floating_margin = margin.clamp(0, 48);
                    window.set_exclusive_zone(effective_zone(
                        reserve_space,
                        current_zone,
                        docked,
                        floating_margin,
                    ));
                    if plate_presented {
                        let next_margin =
                            visibility_margin(hidden, last_h, docked, floating_margin) as f64;
                        let mut s = size.borrow_mut();
                        // The icon row moves on the same canonical update. Snap the
                        // native glass with it so the two surfaces never drift.
                        s.bottom_target = next_margin;
                        if !s.slide_streamed {
                            s.bottom_current = next_margin;
                        }
                    }
                }
                Msg::Reserve(reserve) => {
                    reserve_space = reserve;
                    window.set_exclusive_zone(effective_zone(
                        reserve_space,
                        current_zone,
                        docked,
                        floating_margin,
                    ));
                }
                Msg::Hidden(next_hidden) => {
                    vis_debug(&format!(
                        "msg hidden={next_hidden} presented={plate_presented}"
                    ));
                    hidden = next_hidden;
                    hidden_flag.set(next_hidden);
                    if !next_hidden && plate_presented {
                        // The money line: is this reveal starting with a surface width
                        // that disagrees with the model? If so the slide begins at the
                        // stale (pre-hide, magnified) width and only the first tick
                        // corrects it -- the plate arriving already expanded.
                        let s = size.borrow();
                        let want = s.target.0.round() as i32;
                        if s.applied.0 != want {
                            vis_debug(&format!(
                                "REVEAL STALE WIDTH surface={} want={want} (delta={})",
                                s.applied.0,
                                (s.applied.0 - want).abs()
                            ));
                        }
                    }
                    if plate_presented {
                        let mut s = size.borrow_mut();
                        s.visibility_motion = true;
                        s.bottom_target =
                            visibility_margin(hidden, last_h, docked, floating_margin) as f64;
                        // Going off screen with a width ease still in flight strands it:
                        // the frame clock all but stops out there, so the surface would
                        // keep the half-shrunk width until some tick hundreds of ms later
                        // (measured: 693ms), and a reveal inside that window slides the
                        // plate up at the stale width. Nobody can see an ease off screen,
                        // so land it now.
                        if next_hidden && s.current.0 != s.target.0 {
                            s.current.0 = s.target.0;
                            let landed = (s.current.0.round() as i32, s.current.1.round() as i32);
                            if landed != s.applied {
                                drop(s);
                                apply_size(landed);
                                size.borrow_mut().applied = landed;
                            }
                        }
                    }
                }
                Msg::Animation(duration) => {
                    visibility_animation_ms.set(duration.min(1_000));
                }
                Msg::Shape(mut next_shape) => {
                    // Shape updates carry tunables; dock mode remains the owner
                    // of the per-corner presentation state.
                    next_shape.flat_bottom = docked;
                    *plate_shape.borrow_mut() = next_shape;
                    window.set_exclusive_zone(effective_zone(
                        reserve_space,
                        current_zone,
                        docked,
                        floating_margin,
                    ));
                    if plate_presented {
                        let next_margin =
                            visibility_margin(hidden, last_h, docked, floating_margin) as f64;
                        let mut s = size.borrow_mut();
                        s.bottom_target = next_margin;
                        if !s.slide_streamed {
                            s.bottom_current = next_margin;
                        }
                        if let Some(mask) = plate_mask.borrow().as_ref() {
                            mask.apply(
                                s.applied.0 + EDGE_BLEED * 2,
                                s.applied.1,
                                &plate_shape.borrow(),
                            );
                        }
                    }
                    plate_canvas.queue_draw();
                }
                Msg::Style(next_style) => {
                    *plate_style.borrow_mut() = next_style;
                    plate_canvas.queue_draw();
                }
                Msg::Outline(next_outline) => {
                    *plate_outline.borrow_mut() = next_outline;
                    plate_canvas.queue_draw();
                }
                Msg::Slide(p, travel) => {
                    if plate_presented && p.is_finite() {
                        let p = p.clamp(0.0, 1.0);
                        let shown =
                            visibility_margin(false, last_h, docked, floating_margin) as f64;
                        let off = visibility_margin(true, last_h, docked, floating_margin) as f64;
                        let mut s = size.borrow_mut();
                        if !s.slide_streamed {
                            vis_debug(&format!(
                                "slide stream takeover p={p:.3} travel={travel:.0}"
                            ));
                        }
                        s.slide_streamed = true;
                        s.last_slide_at = Some(std::time::Instant::now());
                        s.visibility_motion = true;
                        // Rigid visible-path motion: displace by the SAME main
                        // pixels as the icon layer, whose shared travel is
                        // longer than ours. Individual bouncing icons add their
                        // own clearance correction; following that would make
                        // the whole dock's slide feel deeper.
                        // Dipping below our own hidden margin is fine; deeper
                        // off-screen is still off-screen.
                        s.bottom_current = if travel.is_finite() && travel > 0.0 {
                            shown - (1.0 - p) * travel
                        } else {
                            off + (shown - off) * p
                        };
                        // Applied on receipt, like magnified width frames: waiting a
                        // tick would reintroduce the transport lag the frontend's
                        // lead evaluation just paid off.
                        let next_bottom = s.bottom_current.round() as i32;
                        if next_bottom != s.bottom_applied {
                            window.set_margin(Edge::Bottom, next_bottom);
                            // Margin moves commit no buffer; queue the CANVAS (see
                            // the tick loop's note) so this step gets presented.
                            plate_canvas.queue_draw();
                            s.bottom_applied = next_bottom;
                        }
                    }
                }
                Msg::SlideHold => {
                    if plate_presented {
                        vis_debug("slidehold: streamed mode armed");
                        let mut s = size.borrow_mut();
                        s.slide_streamed = true;
                        s.last_slide_at = Some(std::time::Instant::now());
                    }
                }
                Msg::SlideDone => {
                    let mut s = size.borrow_mut();
                    vis_debug(&format!("slidedone (streamed={})", s.slide_streamed));
                    if s.slide_streamed {
                        s.slide_streamed = false;
                        s.last_slide_at = None;
                        s.bottom_current = s.bottom_target;
                        let next_bottom = s.bottom_current.round() as i32;
                        if next_bottom != s.bottom_applied {
                            window.set_margin(Edge::Bottom, next_bottom);
                            plate_canvas.queue_draw();
                            s.bottom_applied = next_bottom;
                        }
                    }
                }
                Msg::Quit => {
                    app.quit();
                    break;
                }
            }
            // Any message may have moved a target away from where the surface currently
            // is. Re-arming is a bool check when already ticking, so this stays blanket
            // rather than trying to enumerate which handlers can start motion — the tick
            // itself stops on the first settled frame.
            start_anim();
        }
    });
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn docked_zero_margin_preserves_the_effective_reserved_boundary() {
        assert_eq!(resting_margin(false, 18), 18);
        assert_eq!(applied_zone(100, false, 18), 100);
        assert_eq!(resting_margin(true, 18), 0);
        assert_eq!(applied_zone(100, true, 18), 118);
        assert_eq!(
            applied_zone(100, false, 18) + resting_margin(false, 18),
            118
        );
        assert_eq!(applied_zone(100, true, 18) + resting_margin(true, 18), 118);
    }

    #[test]
    fn visibility_controls_reservation_and_moves_the_plate_offscreen() {
        assert_eq!(effective_zone(true, 100, false, 8), 100);
        assert_eq!(effective_zone(true, 100, true, 8), 108);
        assert_eq!(effective_zone(false, 100, false, 8), 0);
        assert_eq!(visibility_margin(false, 70, false, 8), 8);
        assert_eq!(visibility_margin(false, 70, true, 8), 0);
        assert_eq!(visibility_margin(true, 70, false, 8), -72);
        assert_eq!(visibility_margin(true, 70, true, 8), -72);
    }

    #[test]
    fn plate_css_neutralizes_theme_owned_toplevel_rounding() {
        assert!(PLATE_WINDOW_CSS.contains("window.csd"));
        assert!(PLATE_WINDOW_CSS.contains("border-radius: 0"));
    }

    #[test]
    fn outline_style_and_colors_are_normalized_at_the_helper_boundary() {
        assert_eq!(
            PlateOutlineStyle::from_name("glass"),
            PlateOutlineStyle::Glass
        );
        assert_eq!(
            PlateOutlineStyle::from_name("unknown"),
            PlateOutlineStyle::Dual
        );
        let outline = PlateOutline {
            style: PlateOutlineStyle::Dual,
            outer: (-1.0, 0.5, 2.0),
            inner: (f64::NAN, 0.25, 0.75),
            glass_deep_depth: f64::NAN,
            glass_deep_light: -1.0,
            glass_rim_depth: 20.0,
            glass_rim_light: 2.0,
            glass_outer_width: 0.0,
            glass_outer_opacity: f64::INFINITY,
            glass_outer_plus_darker: false,
            glass_outer_center_strength: 2.0,
            glass_outer_corner_reach: f64::NAN,
        }
        .normalized();
        assert_eq!(outline.outer, (0.0, 0.5, 1.0));
        assert_eq!(outline.inner, (0.0, 0.25, 0.75));
        assert_eq!(outline.glass_deep_depth, 25.6);
        assert_eq!(outline.glass_deep_light, 0.0);
        assert_eq!(outline.glass_rim_depth, 12.0);
        assert_eq!(outline.glass_rim_light, 1.0);
        assert_eq!(outline.glass_outer_width, 0.25);
        assert_eq!(outline.glass_outer_opacity, 0.5);
        assert!(!outline.glass_outer_plus_darker);
        assert_eq!(outline.glass_outer_center_strength, 1.0);
        assert_eq!(
            outline.glass_outer_corner_reach,
            DEFAULT_GLASS_OUTER_CORNER_REACH
        );
    }

    #[test]
    fn glass_inner_effect_starts_after_the_dark_stroke() {
        assert_eq!(glass_inner_effect_edge(1.0), 1.5);
        assert_eq!(glass_inner_effect_edge(2.0), 3.0);
        assert_eq!(glass_inner_effect_edge(0.25), 0.5);
    }
}
