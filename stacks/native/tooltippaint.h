#pragma once
#include <cairo.h>

class QImage;

// Port of the dock tooltip renderer (src/bin/surfboard-tooltip.rs and
// src/bin/surfboard_tooltip/paint.rs). Keep the two in step: any tuning change
// to the helper's geometry or glass equations must land here as well. The
// deliberate extensions are `Paint::continuousArrowLight` and
// `Paint::plateRules`, which the helper does not have (the user keeps the dock
// tooltip as it is).
//
// Values, clamps and defaults mirror the helper's `TooltipShape`, `TooltipFill`,
// `TooltipOutline` and `GlassPaint` so a QML surface fed the dock's live
// `surfaces.tooltip` settings paints the same pixels the tooltip helper does.
namespace tooltip {

struct Shape {
    double radius = 5.0;
    double k = 0.8;
    double arrowHeight = 8.0;
    double arrowHalf = 6.3;
    double shoulder = 4.0;
    double tipRadius = 1.6;
    double inset = 1.0;
    Shape normalized() const;
};

struct GlassPaint {
    double deepDepth = 12.0;
    double deepLight = 0.055;
    double rimDepth = 1.8;
    double rimLight = 0.28;
    double outerWidth = 1.0;
    double outerOpacity = 0.5;
    bool outerPlusDarker = true;
    double outerCenterStrength = 0.45;
    double outerCornerReach = 0.30;
    GlassPaint normalized() const;
};

enum class OutlineStyle { Dual, Glass };

struct Paint {
    OutlineStyle outline = OutlineStyle::Dual;
    double fillRgb[3] = {5.0 / 255.0, 5.0 / 255.0, 5.0 / 255.0};
    double fillOpacity = 0.5;
    double outerRgb[3] = {0x12 / 255.0, 0x12 / 255.0, 0x12 / 255.0};
    double innerRgb[3] = {1.0, 1.0, 1.0};
    GlassPaint glass;
    // Stacks-only, off by default so pills and the helper mirror stay exact.
    // The Grid panel's deep plate glow shows the helper's pointer cut-out as a
    // darker column; this mode runs the glow straight across the pointer's
    // mouth and down into the pointer, and bends the rim around the outline.
    bool continuousArrowLight = false;
    // Stacks-only, for the Grid panel, which wears the dock plate's glass:
    // paint by the plate helper's rules (src/bin/surfboard-plate.rs) where they
    // differ from the tooltip's. Dual corners take the squircle's k (the
    // tooltip draws Dual as circles), and the plus-darker ring's side stop
    // clamps at 0.005 of the width (the tooltip's 0.05 swallows corner reach
    // on a wide panel).
    bool plateRules = false;
    // Grid panel only for now (with continuousArrowLight): the light as
    // Rex's glass measures (2026-11-09). The top and bottom light swells to the
    // middle of the edge in a cosine bell (0.70 at the ends), the rim runs down
    // the sides fading out at mid-height, and the glow falls off exponentially.
    // Built at device resolution in fine steps and added to the panel dithered,
    // so the faint glow has no contour bands.
    bool bellRim = false;
    // bellRim's shape, defaulting to Rex's measured constants. The dock's
    // menu helper sets them from the Kvantum theme's "menu_glass_*" keys, so
    // its pointed root menu wears the glass that Kvantum draws on submenus:
    // the bell's share at the ends of an edge, the side rim's share next to
    // the corners and at mid-height (0 fades it out, as the Grid does) with
    // the curve between them (1 linear), the glow's exponential falloff, and
    // the light's colour (white; alpha scales it).
    double bellEnds = 0.70;
    double sideRim = 0.35;
    double sideRimMiddle = 0.0;
    double sideRimCurve = 1.0;
    double glowFalloff = 2.5;
    double lightRgba[4] = {1.0, 1.0, 1.0, 1.0};
    // The menu helper's, off by default so every dock surface stays as it is.
    // ringInside: the dark ring is a band inside the body's edge, from it to
    // its width in, with the light starting where it ends -- as Kvantum draws
    // a menu's outer outline -- instead of a stroke astride the edge, whose
    // outer half falls outside the fill and reads fainter.
    // pointerGlowFollowsOutline (with bellRim and continuousArrowLight): the
    // glow is built from the rim's contours, whose pointer shrinks with depth,
    // so it bends into the pointer and fades there as it fades from any edge.
    // Without it the glow runs straight across the pointer's mouth and fills
    // the pointer at its peak, which on a menu reads as a lighter triangle.
    bool ringInside = false;
    bool pointerGlowFollowsOutline = false;
    Paint normalized() const;
    double cubicK(const Shape &shape) const;
};

// The complete squircle body plus pointer at `inset`. `arrowOffset` moves the
// pointer from the horizontal centre, limited by the body's rounded corners.
void appendPath(cairo_t *cr, double width, double height, double inset, const Shape &shape,
                double cubicK, double arrowOffset);
// The closed body without the pointer opening.
void appendBodyPath(cairo_t *cr, double width, double height, double inset, const Shape &shape,
                    double cubicK);

// Paint the tooltip into a context whose user space is logical pixels. The
// caller applies any device scale first, as GTK does for the helper.
// With bandBottom > bandTop, only those rows (logical px) are drawn.
void paint(cairo_t *cr, double width, double height, const Shape &shape, const Paint &paint,
           double arrowOffset, double bandTop = 0.0, double bandBottom = 0.0);

// Convenience for tests and the QML item: paint into a premultiplied ARGB32
// QImage of `width * scale` by `height * scale` device pixels, or with
// endRow > firstRow only those device rows. With Paint::continuousArrowLight
// a band costs in proportion to its rows, so the pointer's rows can be
// redrawn alone when it moves.
void render(QImage &image, double width, double height, double scale, const Shape &shape,
            const Paint &paint, double arrowOffset, int firstRow = 0, int endRow = 0);

} // namespace tooltip
