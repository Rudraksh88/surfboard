#include "tooltippaint.h"
#include <QImage>
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <functional>
#include <limits>
#include <optional>
#include <vector>

namespace tooltip {
namespace {

constexpr double kDualCubicK = 0.552'284'749'8;
constexpr double kArrowFlankBudget = 0.98;
constexpr double kArrowShoulderReserve = 0.125;
constexpr double kArrowBodyClearance = 2.0;

double finiteOr(double value, double fallback) { return std::isfinite(value) ? value : fallback; }

double finiteClamped(double value, double fallback, double min, double max) {
    return std::isfinite(value) ? std::clamp(value, min, max) : fallback;
}

double channel(double value) { return std::isfinite(value) ? std::clamp(value, 0.0, 1.0) : 0.0; }

// One coherent rounded-arrow solution (helper `ArrowCurve`). Shoulder and tip
// rounding both consume distance along the same flank.
struct ArrowCurve {
    double half, shoulder, tip, tipControl, apexHeight, ux, uy;

    static std::optional<ArrowCurve> make(const Shape &shape, double bodyWidth, double bodyRadius) {
        const double height = std::max(shape.arrowHeight, 0.0);
        if (height <= std::numeric_limits<double>::epsilon()) return std::nullopt;
        const double half = std::max(std::min(shape.arrowHalf, bodyWidth * 0.22), 0.0);
        const double flank = std::hypot(half, height);
        if (flank <= std::numeric_limits<double>::epsilon()) return std::nullopt;

        const double bodyRoom = std::max(bodyWidth * 0.5 - bodyRadius - half - kArrowBodyClearance, 0.0);
        const double requestedShoulder = std::min(std::max(shape.shoulder, 0.0), bodyRoom);
        const double requestedTip = std::max(shape.tipRadius, 0.0);
        const double budget = flank * kArrowFlankBudget;
        const double shoulderReserve = std::min(requestedShoulder, budget * kArrowShoulderReserve);
        const double tip = std::min(requestedTip, std::max(budget - shoulderReserve, 0.0));
        const double shoulder = std::min(requestedShoulder, std::max(budget - tip, 0.0));
        const double tipCircleRadius = tip * half / height;
        const double tipHalfArc = std::atan2(height, half);
        const double tipControl = 4.0 / 3.0 * tipCircleRadius * std::tan(tipHalfArc / 4.0);
        const double apexHeight = std::max(height - (flank - half) / height * tip, 0.0);
        return ArrowCurve{half, shoulder, tip, tipControl, apexHeight, -half / flank, height / flank};
    }

    double extent() const { return half + shoulder; }

    double centerX(double width, double inset, double radius, double offset) const {
        const double room = std::max(width / 2.0 - inset - radius - extent() - kArrowBodyClearance, 0.0);
        return width / 2.0 + std::clamp(offset, -room, room);
    }
};

double glassInnerEffectEdge(double outerWidth) { return std::max(outerWidth + outerWidth / 2.0, 0.5); }

struct GlassGeometry {
    double bodyBottom, arrowCenterX, arrowGapHalf, arrowShoulder, arrowHeight;
};

using PathFn = std::function<void(cairo_t *, double)>;

void paintPlusDarkerOuterRing(cairo_t *cr, double width, double bodyRadius, const GlassPaint &glass,
                              double minSideStop, const PathFn &appendPath, double ringInset) {
    if (width <= 0.0 || glass.outerOpacity <= 0.0) return;
    const double sideStop =
        std::clamp((bodyRadius * glass.outerCornerReach + glass.outerWidth) / width, minSideStop, 0.25);
    const double centerOpacity = glass.outerOpacity * glass.outerCenterStrength;
    cairo_pattern_t *darken = cairo_pattern_create_linear(0.0, 0.0, width, 0.0);
    cairo_pattern_add_color_stop_rgba(darken, 0.0, 0.0, 0.0, 0.0, glass.outerOpacity);
    cairo_pattern_add_color_stop_rgba(darken, sideStop, 0.0, 0.0, 0.0, centerOpacity);
    cairo_pattern_add_color_stop_rgba(darken, 1.0 - sideStop, 0.0, 0.0, 0.0, centerOpacity);
    cairo_pattern_add_color_stop_rgba(darken, 1.0, 0.0, 0.0, 0.0, glass.outerOpacity);

    cairo_save(cr);
    cairo_set_operator(cr, CAIRO_OPERATOR_OVER);
    appendPath(cr, ringInset);
    cairo_set_source(cr, darken);
    cairo_set_line_width(cr, glass.outerWidth);
    cairo_stroke(cr);
    cairo_restore(cr);
    cairo_pattern_destroy(darken);
}

void paintLegacyOuterRing(cairo_t *cr, const GlassPaint &glass, const PathFn &appendPath, double ringInset) {
    cairo_save(cr);
    cairo_set_operator(cr, CAIRO_OPERATOR_SOURCE);
    appendPath(cr, ringInset);
    cairo_set_source_rgba(cr, 0.0, 0.0, 0.0, glass.outerOpacity);
    cairo_set_line_width(cr, glass.outerWidth);
    cairo_stroke(cr);
    cairo_restore(cr);
}

void strokeBands(cairo_t *lcr, const PathFn &path, double innerEdge, double step, std::size_t steps,
                 double amount) {
    for (std::size_t i = 0; i < steps; ++i) {
        const double inset = innerEdge + static_cast<double>(i) * step;
        const double alpha = amount * (1.0 - static_cast<double>(i) / static_cast<double>(steps));
        path(lcr, inset);
        cairo_set_source_rgba(lcr, 1.0, 1.0, 1.0, alpha);
        cairo_set_line_width(lcr, step + 0.5);
        cairo_stroke(lcr);
    }
}

void maskAndAdd(cairo_t *lcr, cairo_pattern_t *mask) {
    cairo_set_operator(lcr, CAIRO_OPERATOR_DEST_IN);
    cairo_set_source(lcr, mask);
    cairo_paint(lcr);
    cairo_pop_group_to_source(lcr);
    cairo_set_operator(lcr, CAIRO_OPERATOR_ADD);
    cairo_paint(lcr);
    cairo_pattern_destroy(mask);
}

// Preserve fill alpha while adding light to its premultiplied RGB: zero the
// light map's alpha bytes, then ADD inside the outline. See docs on plus-lighter.
void addLightMap(cairo_t *cr, cairo_surface_t *light, int w, int h, const PathFn &appendPath,
                 double innerEdge, int rowTop = 0) {
    cairo_surface_flush(light);
    if (unsigned char *data = cairo_image_surface_get_data(light)) {
        const int stride = cairo_image_surface_get_stride(light);
        for (int y = 0; y < h; ++y) {
            auto *row = reinterpret_cast<std::uint32_t *>(data + static_cast<std::ptrdiff_t>(y) * stride);
            for (int x = 0; x < w; ++x) row[x] &= 0x00FF'FFFFu;
        }
        cairo_surface_mark_dirty(light);
    }

    cairo_save(cr);
    appendPath(cr, innerEdge);
    cairo_clip(cr);
    cairo_set_operator(cr, CAIRO_OPERATOR_ADD);
    cairo_set_source_surface(cr, light, 0.0, rowTop);
    cairo_paint(cr);
    cairo_restore(cr);
}

void paintPlusLighterPairs(cairo_t *cr, double width, double height, double bodyRadius,
                           const GlassGeometry &geometry, double innerEdge,
                           const std::pair<double, double> (&pairs)[2], const PathFn &appendPath,
                           const PathFn &appendBodyPath) {
    const int w = static_cast<int>(std::ceil(width));
    const int h = static_cast<int>(std::ceil(height));
    if (w <= 0 || h <= 0) return;
    cairo_surface_t *light = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, w, h);
    if (cairo_surface_status(light) != CAIRO_STATUS_SUCCESS) {
        cairo_surface_destroy(light);
        return;
    }
    {
        cairo_t *lcr = cairo_create(light);
        for (const auto &[depth, amount] : pairs) {
            if (depth <= 0.0 || amount <= 0.0) continue;
            const auto steps = static_cast<std::size_t>(std::max(std::ceil(depth), 1.0));
            const double step = depth / static_cast<double>(steps);

            // Treat the body as its own closed squircle so its lower contour
            // receives exactly the same light as the upper contour. The
            // pointer opening is then cut out explicitly.
            cairo_save(lcr);
            cairo_push_group(lcr);
            strokeBands(lcr, appendBodyPath, innerEdge, step, steps, amount);

            const double bodyHeight = std::max(geometry.bodyBottom, 1.0);
            const double fade = std::clamp((innerEdge + bodyRadius * 0.5 + depth) / bodyHeight, 0.0, 0.5);
            cairo_pattern_t *mask = cairo_pattern_create_linear(0.0, 0.0, 0.0, geometry.bodyBottom);
            cairo_pattern_add_color_stop_rgba(mask, 0.0, 1.0, 1.0, 1.0, 1.0);
            cairo_pattern_add_color_stop_rgba(mask, fade, 1.0, 1.0, 1.0, 0.0);
            cairo_pattern_add_color_stop_rgba(mask, 1.0 - fade, 1.0, 1.0, 1.0, 0.0);
            cairo_pattern_add_color_stop_rgba(mask, 1.0, 1.0, 1.0, 1.0, 1.0);
            cairo_set_operator(lcr, CAIRO_OPERATOR_DEST_IN);
            cairo_set_source(lcr, mask);
            cairo_paint(lcr);
            cairo_pattern_destroy(mask);

            if (geometry.arrowHeight > std::numeric_limits<double>::epsilon() && geometry.arrowGapHalf > 0.0) {
                const double bandTop = geometry.bodyBottom - innerEdge - depth - 1.0;
                const double bandBottom = geometry.bodyBottom + 1.0;
                const double gap = geometry.arrowGapHalf + 0.5;
                cairo_set_operator(lcr, CAIRO_OPERATOR_CLEAR);
                cairo_rectangle(lcr, geometry.arrowCenterX - gap, bandTop, gap * 2.0,
                                bandBottom - bandTop + geometry.arrowHeight);
                cairo_fill(lcr);
            }
            cairo_pop_group_to_source(lcr);
            cairo_set_operator(lcr, CAIRO_OPERATOR_ADD);
            cairo_paint(lcr);
            cairo_restore(lcr);

            if (geometry.arrowHeight <= std::numeric_limits<double>::epsilon()) continue;

            // Continue the lower body highlight around the real shoulder path
            // and a short way down each flank, inside the opening only.
            cairo_save(lcr);
            const double shoulderClipHalf = geometry.arrowGapHalf + 0.75;
            cairo_rectangle(lcr, geometry.arrowCenterX - shoulderClipHalf,
                            geometry.bodyBottom - innerEdge - depth - 1.0, shoulderClipHalf * 2.0,
                            innerEdge + depth + geometry.arrowHeight + 2.0);
            cairo_clip(lcr);
            cairo_push_group(lcr);
            strokeBands(lcr, appendPath, innerEdge, step, steps, amount * 0.9);
            const double shoulderStart = geometry.bodyBottom - innerEdge - depth - 1.0;
            const double maxReach = std::max(geometry.arrowHeight * 0.58, 1.0);
            const double shoulderReach =
                std::max(std::min(geometry.arrowShoulder * 0.55 + 1.5, maxReach), 1.0);
            const double shoulderEnd = geometry.bodyBottom + shoulderReach;
            const double baselineStop =
                std::clamp((geometry.bodyBottom - shoulderStart) / (shoulderEnd - shoulderStart), 0.0, 1.0);
            cairo_pattern_t *shoulderMask = cairo_pattern_create_linear(0.0, shoulderStart, 0.0, shoulderEnd);
            cairo_pattern_add_color_stop_rgba(shoulderMask, 0.0, 1.0, 1.0, 1.0, 0.0);
            cairo_pattern_add_color_stop_rgba(shoulderMask, baselineStop, 1.0, 1.0, 1.0, 1.0);
            cairo_pattern_add_color_stop_rgba(shoulderMask, 1.0, 1.0, 1.0, 1.0, 0.0);
            maskAndAdd(lcr, shoulderMask);
            cairo_restore(lcr);

            // A separate, restrained pass lights only the tip and the last
            // short section of its flanks.
            cairo_save(lcr);
            cairo_push_group(lcr);
            strokeBands(lcr, appendPath, innerEdge, step, steps, std::min(amount * 1.6, 1.0));
            const double tipY = geometry.bodyBottom + geometry.arrowHeight;
            const double tipReach = std::max(std::min(innerEdge + depth * 0.6 + 1.5, geometry.arrowHeight), 1.0);
            cairo_pattern_t *tipMask = cairo_pattern_create_linear(0.0, tipY - tipReach, 0.0, tipY);
            cairo_pattern_add_color_stop_rgba(tipMask, 0.0, 1.0, 1.0, 1.0, 0.0);
            cairo_pattern_add_color_stop_rgba(tipMask, 0.18, 1.0, 1.0, 1.0, 0.18);
            cairo_pattern_add_color_stop_rgba(tipMask, 0.55, 1.0, 1.0, 1.0, 0.62);
            cairo_pattern_add_color_stop_rgba(tipMask, 1.0, 1.0, 1.0, 1.0, 1.0);
            maskAndAdd(lcr, tipMask);
            cairo_restore(lcr);
        }
        cairo_destroy(lcr);
    }

    addLightMap(cr, light, w, h, appendPath, innerEdge);
    cairo_surface_destroy(light);
}

// Stacks-only replacement for the pointer handling above (Paint::
// continuousArrowLight). The helper clears a column of every band above the
// pointer, as tall as the band is deep, and repaints it with pointer contours
// faded out above the mouth. A tooltip's 6 px glow hides that; the plate's
// 26 px glow shows a darker column with hard sides. Here:
//  - the deep glow runs straight across the mouth like the rest of the lower
//    contour, and each column of the pointer continues the glow's brightest
//    value just above the mouth (the pointer is narrow enough that a true
//    inner glow would sit near that value anyway);
//  - the rim follows the outline: its contours are the outline with the
//    pointer shrinking with depth (`appendRimPath`), so the rim bends around
//    the shoulders and the tip without a line across the mouth.
// Both keep the helper's band strokes and vertical body fade, so everything
// away from the pointer is unchanged. Its 1x light maps cover rows rowTop to
// rowTop + rowCount only, so a band of the surface renders at the band's cost.
void paintContinuousArrowLight(cairo_t *cr, double width, double height, double bodyRadius,
                               const GlassGeometry &geometry, double innerEdge, double glowLine,
                               const std::pair<double, double> (&pairs)[2], const PathFn &appendPath,
                               const PathFn &appendBodyPath, const PathFn &appendRimPath, int rowTop,
                               int rowCount) {
    const int w = static_cast<int>(std::ceil(width));
    const int fullHeight = static_cast<int>(std::ceil(height));
    const int h = rowCount;
    if (w <= 0 || h <= 0) return;
    // Contexts on the row-range surfaces keep the full surface's coordinates.
    auto begin = [rowTop](cairo_surface_t *surface) {
        cairo_t *c = cairo_create(surface);
        cairo_translate(c, 0.0, -rowTop);
        return c;
    };
    cairo_surface_t *light = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, w, h);
    cairo_surface_t *band = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, w, h);
    cairo_surface_t *pointer = cairo_image_surface_create(CAIRO_FORMAT_A8, w, h);
    const bool ready = cairo_surface_status(light) == CAIRO_STATUS_SUCCESS
        && cairo_surface_status(band) == CAIRO_STATUS_SUCCESS
        && cairo_surface_status(pointer) == CAIRO_STATUS_SUCCESS;
    if (ready) {
        // Coverage of the pointer below the glow's outermost band.
        cairo_t *pcr = begin(pointer);
        cairo_rectangle(pcr, 0.0, glowLine, w, fullHeight - glowLine);
        cairo_clip(pcr);
        appendPath(pcr, innerEdge);
        cairo_fill(pcr);
        cairo_destroy(pcr);
        cairo_surface_flush(pointer);

        cairo_t *lcr = begin(light);
        for (std::size_t index = 0; index < 2; ++index) {
            const auto [depth, amount] = pairs[index];
            if (depth <= 0.0 || amount <= 0.0) continue;
            const auto steps = static_cast<std::size_t>(std::max(std::ceil(depth), 1.0));
            const double step = depth / static_cast<double>(steps);
            const bool glow = index == 0;

            cairo_t *bcr = begin(band);
            cairo_set_operator(bcr, CAIRO_OPERATOR_CLEAR);
            cairo_paint(bcr);
            cairo_set_operator(bcr, CAIRO_OPERATOR_OVER);
            strokeBands(bcr, glow ? appendBodyPath : appendRimPath, innerEdge, step, steps, amount);
            cairo_surface_flush(band);
            if (glow) {
                auto *pixels = cairo_image_surface_get_data(band);
                const int stride = cairo_image_surface_get_stride(band);
                const auto *coverage = cairo_image_surface_get_data(pointer);
                const int coverageStride = cairo_image_surface_get_stride(pointer);
                const int line = std::clamp(static_cast<int>(std::floor(glowLine)), 0, fullHeight - 1);
                const int first = std::max(line - 2, rowTop), last = std::min(fullHeight, rowTop + h);
                auto pixel = [&](int x, int y) -> std::uint32_t & {
                    return reinterpret_cast<std::uint32_t *>(pixels + static_cast<std::ptrdiff_t>(y - rowTop) * stride)[x];
                };
                if (line >= rowTop && line < last) {
                    for (int x = 0; x < w; ++x) {
                        std::uint32_t edge = 0;
                        for (int y = first; y <= line; ++y) edge = std::max(edge, pixel(x, y) >> 24);
                        for (int y = line; y < last; ++y) {
                            const std::uint32_t c = coverage[static_cast<std::ptrdiff_t>(y - rowTop) * coverageStride + x];
                            const std::uint32_t value = (edge * c + 127) / 255;
                            // White light: premultiplied channels equal alpha.
                            if (value > (pixel(x, y) >> 24)) pixel(x, y) = value * 0x0101'0101u;
                        }
                    }
                }
                cairo_surface_mark_dirty(band);
            }
            const double bodyHeight = std::max(geometry.bodyBottom, 1.0);
            const double fade = std::clamp((innerEdge + bodyRadius * 0.5 + depth) / bodyHeight, 0.0, 0.5);
            cairo_pattern_t *mask = cairo_pattern_create_linear(0.0, 0.0, 0.0, geometry.bodyBottom);
            cairo_pattern_add_color_stop_rgba(mask, 0.0, 1.0, 1.0, 1.0, 1.0);
            cairo_pattern_add_color_stop_rgba(mask, fade, 1.0, 1.0, 1.0, 0.0);
            cairo_pattern_add_color_stop_rgba(mask, 1.0 - fade, 1.0, 1.0, 1.0, 0.0);
            cairo_pattern_add_color_stop_rgba(mask, 1.0, 1.0, 1.0, 1.0, 1.0);
            cairo_set_operator(bcr, CAIRO_OPERATOR_DEST_IN);
            cairo_set_source(bcr, mask);
            cairo_paint(bcr);
            cairo_pattern_destroy(mask);
            cairo_destroy(bcr);

            cairo_set_operator(lcr, CAIRO_OPERATOR_ADD);
            cairo_set_source_surface(lcr, band, 0.0, rowTop);
            cairo_paint(lcr);
        }
        cairo_destroy(lcr);
        addLightMap(cr, light, w, h, appendPath, innerEdge, rowTop);
    }
    cairo_surface_destroy(pointer);
    cairo_surface_destroy(band);
    cairo_surface_destroy(light);
}

// Paint::bellRim (the Grid panel for now). Rex's glass, measured from a
// screenshot (2026-11-09): the top and bottom light is strongest mid-edge and
// falls to 0.70 of that at the ends on a cosine, at any panel width; a thin rim
// runs down each side, strongest at the corners and gone at mid-height; the
// glow under the rim falls off fast, then slowly.
constexpr double kPi = 3.14159265358979323846;
constexpr double kBellEnds = 0.70;
constexpr double kSideRim = 0.35;
constexpr double kGlowFalloff = 2.5;

double bell(double t, double ends = kBellEnds) {
    return (1.0 + ends) / 2.0 + (1.0 - ends) / 2.0 * std::cos(2.0 * kPi * (std::clamp(t, 0.0, 1.0) - 0.5));
}

// exp(-k u), shifted and rescaled so it starts at 1 and ends at 0 without a kink;
// linear when k is (almost) zero. addBands takes a plain function, so the
// falloff in use is set here for the duration of one paint.
thread_local double g_glowFalloff = kGlowFalloff;
double glowFalloff(double u) {
    const double k = g_glowFalloff;
    if (k < 1e-4) return 1.0 - u;
    const double end = std::exp(-k);
    return (std::exp(-k * u) - end) / (1.0 - end);
}

// The helper's top/bottom fade (its linear gradient over the body's height):
// 1 at either edge, 0 from `fade` in.
double edgeFade(double t, double fade) {
    if (t <= 0.0 || t >= 1.0) return 1.0;
    if (fade <= 1e-9) return 0.0;
    if (t < fade) return 1.0 - t / fade;
    if (t > 1.0 - fade) return (t - (1.0 - fade)) / fade;
    return 0.0;
}

// Triangular dither in (-1, 1) code values, fixed per device pixel so a band
// redrawn alone matches the body around it: ditherRow once per absolute device
// row, then dither per column.
std::uint32_t mixBits(std::uint32_t v) {
    v ^= v >> 16; v *= 0x7feb'352du; v ^= v >> 15; v *= 0x846c'a68bu; v ^= v >> 16;
    return v;
}
std::uint32_t ditherRow(int y) { return mixBits(static_cast<std::uint32_t>(y) + 0x85eb'ca77u); }
double dither(int x, std::uint32_t row) {
    const std::uint32_t hash = mixBits(static_cast<std::uint32_t>(x) * 0x9e37'79b1u ^ row);
    return (hash & 0xffffu) / 65536.0 + (hash >> 16) / 65536.0 - 1.0;
}

// Contour bands added (not composited over each other), each at `scale` times
// its shape's value at its depth fraction. Adjacent bands overlap by half a
// pixel, so the light builds to (step + 0.5) / step times a band's alpha;
// callers pass the inverse of that as `scale` and multiply it back out.
void addBands(cairo_t *c, const PathFn &path, double innerEdge, double step, std::size_t steps, double scale,
              double (*shape)(double)) {
    cairo_set_operator(c, CAIRO_OPERATOR_ADD);
    for (std::size_t i = 0; i < steps; ++i) {
        path(c, innerEdge + static_cast<double>(i) * step);
        cairo_set_source_rgba(c, 1.0, 1.0, 1.0, scale * shape(static_cast<double>(i) / static_cast<double>(steps)));
        cairo_set_line_width(c, step + 0.5);
        cairo_stroke(c);
    }
}

double linearFalloff(double u) { return 1.0 - u; }

// The bellRim light, written straight into the panel's pixels. The rim, crisp,
// is an A8 map at device resolution. The glow, soft, is an A8 map at logical
// resolution (one contour band per pixel, as the helper builds its light),
// drawn only in the top and bottom bands where its fade lets it show, and read
// back bilinearly. Both hold their bands at full strength (fine steps however
// faint the setting); the fades, the bell and the side rim shape them per
// pixel, and the sum goes into the colour channels with dither. Alpha is left
// alone, as addLightMap leaves it (plus-lighter). Rows the glow does not reach
// are visited only where the side rim can be. False when the target is not a
// plain ARGB32 image (the caller then paints the ordinary light).
// The shape of the bell light (Paint's bellRim fields, normalized).
struct BellShape {
    double ends = kBellEnds, side = kSideRim, sideMiddle = 0.0, sideCurve = 1.0, falloff = kGlowFalloff;
    double rgb[3] = {1.0, 1.0, 1.0};
    bool glowFollowsOutline = false; // Paint::pointerGlowFollowsOutline
};

bool paintBellLight(cairo_t *cr, double width, double bodyRadius, const GlassGeometry &geometry,
                    double innerEdge, double glowLine, const std::pair<double, double> (&pairs)[2],
                    const PathFn &appendPath, const PathFn &appendBodyPath, const PathFn &appendRimPath,
                    const BellShape &shape) {
    cairo_surface_t *target = cairo_get_target(cr);
    if (cairo_surface_get_type(target) != CAIRO_SURFACE_TYPE_IMAGE
        || cairo_image_surface_get_format(target) != CAIRO_FORMAT_ARGB32)
        return false;
    cairo_matrix_t m;
    cairo_get_matrix(cr, &m);
    if (m.xy != 0.0 || m.yx != 0.0 || m.xx <= 0.0 || m.yy <= 0.0) return false;
    const int w = cairo_image_surface_get_width(target), h = cairo_image_surface_get_height(target);
    if (w <= 0 || h <= 0) return true;

    // Rows the caller's clip (a band of the surface) allows.
    double cx1, cy1, cx2, cy2;
    cairo_clip_extents(cr, &cx1, &cy1, &cx2, &cy2);
    const int r0 = std::clamp(static_cast<int>(std::floor(cy1 * m.yy + m.y0)), 0, h);
    const int r1 = std::clamp(static_cast<int>(std::ceil(cy2 * m.yy + m.y0)), r0, h);
    if (r1 <= r0) return true;

    const auto [glowDepth, glowAmount] = pairs[0];
    const auto [rimDepth, rimAmount] = pairs[1];
    const bool glowOn = glowDepth > 0.0 && glowAmount > 0.0;
    const bool rimOn = rimDepth > 0.0 && rimAmount > 0.0;
    if (!glowOn && !rimOn) return true;
    const double bodyHeight = std::max(geometry.bodyBottom, 1.0);
    auto fadeFor = [&](double depth) {
        return std::clamp((innerEdge + bodyRadius * 0.5 + depth) / bodyHeight, 0.0, 0.5);
    };
    const double glowFade = fadeFor(glowDepth), rimFade = fadeFor(rimDepth);

    // The glow map covers the target's logical rows, with a row of margin
    // either side for the bilinear reads.
    const int glowTop = static_cast<int>(std::floor(-m.y0 / m.yy)) - 1;
    const int gw = static_cast<int>(std::ceil(width)) + 1;
    const int gh = static_cast<int>(std::ceil((h - m.y0) / m.yy)) + 1 - glowTop;
    const double glowBottom = static_cast<double>(glowTop + gh);
    cairo_matrix_t glowMatrix;
    cairo_matrix_init_translate(&glowMatrix, 0.0, -glowTop);

    struct Map {
        cairo_surface_t *surface;
        unsigned char *data = nullptr;
        int stride = 0;
        const unsigned char *row(int y) const { return data + static_cast<std::ptrdiff_t>(y) * stride; }
        unsigned char at(int x, int y) const { return row(y)[x]; }
    };
    auto make = [](int mw, int mh) { return Map{cairo_image_surface_create(CAIRO_FORMAT_A8, mw, mh)}; };
    auto begin = [](Map &map, const cairo_matrix_t &matrix) {
        cairo_t *c = cairo_create(map.surface);
        cairo_set_matrix(c, &matrix);
        return c;
    };
    auto finish = [](Map &map) {
        cairo_surface_flush(map.surface);
        map.data = cairo_image_surface_get_data(map.surface);
        map.stride = cairo_image_surface_get_stride(map.surface);
    };
    Map rim = make(w, h), inner = make(w, h), glow = make(gw, gh), pointer = make(gw, gh);
    const bool ready = cairo_surface_status(rim.surface) == CAIRO_STATUS_SUCCESS
        && cairo_surface_status(inner.surface) == CAIRO_STATUS_SUCCESS
        && cairo_surface_status(glow.surface) == CAIRO_STATUS_SUCCESS
        && cairo_surface_status(pointer.surface) == CAIRO_STATUS_SUCCESS;
    if (ready) {
        // Light stays inside the outline's inner edge.
        cairo_t *icr = begin(inner, m);
        appendPath(icr, innerEdge);
        cairo_fill(icr);
        cairo_destroy(icr);
        finish(inner);

        auto bands = [&](double depth, double &gain, auto &&draw) {
            const auto steps = static_cast<std::size_t>(std::max(std::ceil(depth), 1.0));
            const double step = depth / static_cast<double>(steps);
            const double scale = step / (step + 0.5);
            draw(step, steps, scale);
            gain = scale;
        };
        double rimGain = 0.0, glowGain = 0.0;
        if (rimOn) {
            cairo_t *c = begin(rim, m);
            bands(rimDepth, rimGain, [&](double step, std::size_t steps, double scale) {
                addBands(c, appendRimPath, innerEdge, step, steps, scale, linearFalloff);
            });
            rimGain = rimAmount / rimGain;
            cairo_destroy(c);
        }
        finish(rim);

        if (glowOn) {
            cairo_t *c = begin(glow, glowMatrix);
            g_glowFalloff = shape.falloff;
            // Soft and read back bilinearly: coarser curve flattening costs
            // nothing visible here.
            cairo_set_tolerance(c, 0.5);
            // Only where the fade lets the glow show: the top band, and the
            // bottom band with the pointer below it.
            cairo_rectangle(c, 0.0, -1.0, gw, glowFade * bodyHeight + 2.0);
            cairo_rectangle(c, 0.0, (1.0 - glowFade) * bodyHeight - 1.0, gw,
                            glowBottom - (1.0 - glowFade) * bodyHeight + 2.0);
            cairo_clip(c);
            bands(glowDepth, glowGain, [&](double step, std::size_t steps, double scale) {
                addBands(c, shape.glowFollowsOutline ? appendRimPath : appendBodyPath, innerEdge, step, steps,
                         scale, glowFalloff);
            });
            glowGain = glowAmount / glowGain;
            cairo_destroy(c);

            // Coverage of the pointer below the glow's outermost band.
            cairo_t *pcr = begin(pointer, glowMatrix);
            cairo_rectangle(pcr, 0.0, glowLine, width, glowBottom - glowLine + 1.0);
            cairo_clip(pcr);
            appendPath(pcr, innerEdge);
            cairo_fill(pcr);
            cairo_destroy(pcr);
        }
        finish(glow);
        finish(pointer);

        // As paintContinuousArrowLight: each column of the pointer continues
        // the glow's brightest value just above the mouth.
        const int line = static_cast<int>(std::floor(glowLine)) - glowTop;
        if (glowOn && !shape.glowFollowsOutline && line >= 0 && line < gh) {
            for (int x = 0; x < gw; ++x) {
                unsigned char edge = 0;
                for (int y = std::max(line - 2, 0); y <= line; ++y) edge = std::max(edge, glow.at(x, y));
                for (int y = line; y < gh; ++y) {
                    const unsigned value = (unsigned(edge) * pointer.at(x, y) + 127) / 255;
                    unsigned char &pixel = glow.data[static_cast<std::ptrdiff_t>(y) * glow.stride + x];
                    if (value > pixel) pixel = static_cast<unsigned char>(value);
                }
            }
        }

        // Per column: the bell, and where it reads the glow map.
        std::vector<double> across(static_cast<std::size_t>(w)), fx(static_cast<std::size_t>(w));
        std::vector<int> gx(static_cast<std::size_t>(w));
        for (int x = 0; x < w; ++x) {
            const double lx = (x + 0.5 - m.x0) / m.xx;
            const auto i = static_cast<std::size_t>(x);
            across[i] = bell(lx / width, shape.ends);
            gx[i] = std::clamp(static_cast<int>(std::floor(lx - 0.5)), 0, gw - 2);
            fx[i] = std::clamp(lx - 0.5 - gx[i], 0.0, 1.0);
        }
        // How far in from the outline each light reaches (its bands with a
        // pixel to spare). Rows deeper than the glow reaches from the top and
        // bottom edges hold light only near the sides: the side rim, the
        // glow's contours down the sides, and both their corner arcs, which
        // curve in by up to the corner radius.
        const double rimReach = innerEdge + rimDepth + 2.0, glowReach = innerEdge + glowDepth + 2.0;
        auto sideColumns = [&](double reach) {
            const int left = std::clamp(static_cast<int>(std::ceil(reach * m.xx + m.x0)), 0, w);
            const int right = std::clamp(static_cast<int>(std::floor((width - reach) * m.xx + m.x0)), left, w);
            return std::pair{left, right};
        };
        const auto rimSides = sideColumns(rimReach + bodyRadius);
        const auto glowSides = sideColumns(std::max(glowReach, rimReach) + bodyRadius);
        const int firstDeviceRow = static_cast<int>(std::lround(-m.y0));

        // White light adds one value to all three channels, as it always has.
        const bool white = shape.rgb[0] == 1.0 && shape.rgb[1] == 1.0 && shape.rgb[2] == 1.0;
        const double maxChannel = std::max({shape.rgb[0], shape.rgb[1], shape.rgb[2]});
        cairo_surface_flush(target);
        unsigned char *pixels = cairo_image_surface_get_data(target);
        const int stride = cairo_image_surface_get_stride(target);
        for (int y = r0; y < r1; ++y) {
            const double ly = (y + 0.5 - m.y0) / m.yy;
            const double t = ly / bodyHeight;
            const double glowRow = glowOn ? glowGain * edgeFade(t, glowFade) / 255.0 : 0.0;
            const double rimEdge = rimOn ? edgeFade(t, rimFade) : 0.0;
            const double side = rimOn
                ? shape.sideMiddle + (shape.side - shape.sideMiddle)
                      * std::pow(std::abs(2.0 * std::clamp(t, 0.0, 1.0) - 1.0), shape.sideCurve)
                : 0.0;
            const double rimRow = rimGain * std::max(rimEdge, side) / 255.0;
            if (glowRow <= 0.0 && rimRow <= 0.0) continue;
            const int gy = std::clamp(static_cast<int>(std::floor(ly - 0.5)) - glowTop, 0, gh - 2);
            const double fy = std::clamp(ly - 0.5 - glowTop - gy, 0.0, 1.0);
            const unsigned char *g0 = glow.row(gy), *g1 = glow.row(gy + 1);
            const unsigned char *rimRowData = rim.row(y), *clipRow = inner.row(y);
            auto *row = reinterpret_cast<std::uint32_t *>(pixels + static_cast<std::ptrdiff_t>(y) * stride);
            const std::uint32_t seed = ditherRow(firstDeviceRow + y);
            auto light = [&](int x) {
                const unsigned char clip = clipRow[x];
                if (clip == 0) return;
                const auto i = static_cast<std::size_t>(x);
                double g = 0.0;
                if (glowRow > 0.0) {
                    const int c = gx[i];
                    const unsigned a = g0[c], b = g0[c + 1], d = g1[c], e = g1[c + 1];
                    if (a | b | d | e) {
                        const double top = a + (b - double(a)) * fx[i], bottom = d + (e - double(d)) * fx[i];
                        g = top + (bottom - top) * fy;
                    }
                }
                const unsigned char r = rimRowData[x];
                if (r == 0 && g <= 0.0) return;
                const double value = (glowRow * g + rimRow * r) * across[i] * (clip / 255.0);
                const double n = dither(x, seed) + 0.5;
                const int add = static_cast<int>(std::floor(value * 255.0 + n));
                if (white) {
                    if (add <= 0) return;
                } else if (value * 255.0 * maxChannel + n < 1.0) {
                    return;
                }
                const std::uint32_t p = row[x];
                const auto channelAdd = [&](int shift, double c) {
                    const int a = white ? add : static_cast<int>(std::floor(value * 255.0 * c + n));
                    return static_cast<std::uint32_t>(std::min<int>(((p >> shift) & 0xff) + std::max(a, 0), 255))
                        << shift;
                };
                row[x] = (p & 0xff00'0000u) | channelAdd(16, shape.rgb[0]) | channelAdd(8, shape.rgb[1])
                    | channelAdd(0, shape.rgb[2]);
            };
            const bool glowAcross = glowRow > 0.0 && (ly < glowReach || ly > geometry.bodyBottom - glowReach);
            if (rimEdge > 0.0 || glowAcross) {
                for (int x = 0; x < w; ++x) light(x);
            } else {
                const auto [leftEnd, rightStart] = glowRow > 0.0 ? glowSides : rimSides;
                for (int x = 0; x < leftEnd; ++x) light(x);
                for (int x = rightStart; x < w; ++x) light(x);
            }
        }
        cairo_surface_mark_dirty(target);
    }
    for (Map *map : {&rim, &inner, &glow, &pointer}) cairo_surface_destroy(map->surface);
    return true;
}

void drawGlassOutline(cairo_t *cr, double width, double height, double bodyRadius,
                      const GlassGeometry &geometry, const GlassPaint &glass, double minSideStop,
                      const PathFn &appendPath,
                      const PathFn &appendBodyPath, const PathFn *appendRimPath, double glowLine,
                      int rowTop, int rowCount, bool bell, const BellShape &bellShape, double innerEdge,
                      double ringInset) {
    const std::pair<double, double> pairs[2] = {{glass.deepDepth, glass.deepLight},
                                                {glass.rimDepth, glass.rimLight}};
    if (appendRimPath && bell
        && paintBellLight(cr, width, bodyRadius, geometry, innerEdge, glowLine, pairs, appendPath,
                          appendBodyPath, *appendRimPath, bellShape)) {
    } else if (appendRimPath)
        paintContinuousArrowLight(cr, width, height, bodyRadius, geometry, innerEdge, glowLine, pairs,
                                  appendPath, appendBodyPath, *appendRimPath, rowTop, rowCount);
    else
        paintPlusLighterPairs(cr, width, height, bodyRadius, geometry, innerEdge, pairs, appendPath,
                              appendBodyPath);
    if (glass.outerPlusDarker)
        paintPlusDarkerOuterRing(cr, width, bodyRadius, glass, minSideStop, appendPath, ringInset);
    else
        paintLegacyOuterRing(cr, glass, appendPath, ringInset);
}

} // namespace

Shape Shape::normalized() const {
    Shape s = *this;
    s.radius = std::clamp(finiteOr(radius, 5.0), 0.5, 32.0);
    s.k = std::clamp(finiteOr(k, 0.8), kDualCubicK, 0.95);
    s.arrowHeight = std::clamp(finiteOr(arrowHeight, 8.0), 0.0, 32.0);
    s.arrowHalf = std::clamp(finiteOr(arrowHalf, 6.3), 0.5, 32.0);
    s.shoulder = std::clamp(finiteOr(shoulder, 4.0), 0.0, 32.0);
    s.tipRadius = std::clamp(finiteOr(tipRadius, 1.6), 0.0, 32.0);
    s.inset = std::clamp(finiteOr(inset, 1.0), 0.0, 8.0);
    return s;
}

GlassPaint GlassPaint::normalized() const {
    GlassPaint g = *this;
    g.deepDepth = finiteClamped(deepDepth, 12.0, 0.0, 64.0);
    g.deepLight = finiteClamped(deepLight, 0.055, 0.0, 1.0);
    g.rimDepth = finiteClamped(rimDepth, 1.8, 0.0, 12.0);
    g.rimLight = finiteClamped(rimLight, 0.28, 0.0, 1.0);
    g.outerWidth = finiteClamped(outerWidth, 1.0, 0.25, 3.0);
    g.outerOpacity = finiteClamped(outerOpacity, 0.5, 0.0, 1.0);
    g.outerCenterStrength = finiteClamped(outerCenterStrength, 0.45, 0.0, 1.0);
    g.outerCornerReach = finiteClamped(outerCornerReach, 0.30, 0.0, 1.0);
    return g;
}

Paint Paint::normalized() const {
    Paint p = *this;
    for (int i = 0; i < 3; ++i) {
        p.fillRgb[i] = channel(fillRgb[i]);
        p.outerRgb[i] = channel(outerRgb[i]);
        p.innerRgb[i] = channel(innerRgb[i]);
    }
    p.fillOpacity = std::clamp(finiteOr(fillOpacity, 0.5), 0.0, 1.0);
    p.glass = glass.normalized();
    p.bellEnds = finiteClamped(bellEnds, kBellEnds, 0.0, 1.0);
    p.sideRim = finiteClamped(sideRim, kSideRim, 0.0, 1.0);
    p.sideRimMiddle = finiteClamped(sideRimMiddle, 0.0, 0.0, 1.0);
    p.sideRimCurve = finiteClamped(sideRimCurve, 1.0, 0.1, 8.0);
    p.glowFalloff = finiteClamped(glowFalloff, kGlowFalloff, 0.0, 16.0);
    for (int i = 0; i < 4; ++i) p.lightRgba[i] = channel(lightRgba[i]);
    return p;
}

double Paint::cubicK(const Shape &shape) const {
    return outline == OutlineStyle::Dual && !plateRules ? kDualCubicK : shape.k;
}

void appendPath(cairo_t *cr, double width, double height, double inset, const Shape &shape,
                double cubicK, double arrowOffset) {
    const double left = inset, top = inset;
    const double right = std::max(width - inset, left);
    const double tipY = std::max(height - inset, top);
    const double bodyBottom = std::max(height - shape.arrowHeight - inset, top);
    const double radius = std::max(std::min({shape.radius, (right - left) / 2.0, (bodyBottom - top) / 2.0}), 0.0);
    const double handle = radius * cubicK;
    const auto arrow = ArrowCurve::make(shape, right - left, radius);
    const double cx = arrow ? arrow->centerX(width, inset, radius, arrowOffset) : width / 2.0;

    cairo_new_sub_path(cr);
    cairo_move_to(cr, left + radius, top);
    cairo_line_to(cr, right - radius, top);
    cairo_curve_to(cr, right - radius + handle, top, right, top + radius - handle, right, top + radius);
    cairo_line_to(cr, right, bodyBottom - radius);
    cairo_curve_to(cr, right, bodyBottom - radius + handle, right - radius + handle, bodyBottom,
                   right - radius, bodyBottom);

    if (arrow) {
        const ArrowCurve &a = *arrow;
        const double shoulderStartX = cx + a.extent();
        const double shoulderEndX = cx + a.half + a.ux * a.shoulder;
        const double shoulderEndY = bodyBottom + a.uy * a.shoulder;
        const double tipStartX = cx - a.ux * a.tip;
        const double tipStartY = tipY - a.uy * a.tip;
        const double apexY = bodyBottom + a.apexHeight;

        cairo_line_to(cr, shoulderStartX, bodyBottom);
        cairo_curve_to(cr, cx + a.half + a.shoulder / 3.0, bodyBottom,
                       cx + a.half + a.ux * a.shoulder / 3.0, bodyBottom + a.uy * a.shoulder / 3.0,
                       shoulderEndX, shoulderEndY);
        cairo_line_to(cr, tipStartX, tipStartY);
        cairo_curve_to(cr, tipStartX + a.ux * a.tipControl, tipStartY + a.uy * a.tipControl,
                       cx + a.tipControl, apexY, cx, apexY);
        cairo_curve_to(cr, cx - a.tipControl, apexY,
                       2.0 * cx - (tipStartX + a.ux * a.tipControl), tipStartY + a.uy * a.tipControl,
                       2.0 * cx - tipStartX, tipStartY);
        cairo_line_to(cr, 2.0 * cx - shoulderEndX, shoulderEndY);
        cairo_curve_to(cr, cx - a.half - a.ux * a.shoulder / 3.0, bodyBottom + a.uy * a.shoulder / 3.0,
                       cx - a.half - a.shoulder / 3.0, bodyBottom, 2.0 * cx - shoulderStartX, bodyBottom);
    }

    cairo_line_to(cr, left + radius, bodyBottom);
    cairo_curve_to(cr, left + radius - handle, bodyBottom, left, bodyBottom - radius + handle, left,
                   bodyBottom - radius);
    cairo_line_to(cr, left, top + radius);
    cairo_curve_to(cr, left, top + radius - handle, left + radius - handle, top, left + radius, top);
    cairo_close_path(cr);
}

void appendBodyPath(cairo_t *cr, double width, double height, double inset, const Shape &shape,
                    double cubicK) {
    const double left = inset, top = inset;
    const double right = std::max(width - inset, left);
    const double bottom = std::max(height - shape.arrowHeight - inset, top);
    const double radius = std::max(std::min({shape.radius, (right - left) / 2.0, (bottom - top) / 2.0}), 0.0);
    const double handle = radius * cubicK;

    cairo_new_sub_path(cr);
    cairo_move_to(cr, left + radius, top);
    cairo_line_to(cr, right - radius, top);
    cairo_curve_to(cr, right - radius + handle, top, right, top + radius - handle, right, top + radius);
    cairo_line_to(cr, right, bottom - radius);
    cairo_curve_to(cr, right, bottom - radius + handle, right - radius + handle, bottom, right - radius, bottom);
    cairo_line_to(cr, left + radius, bottom);
    cairo_curve_to(cr, left + radius - handle, bottom, left, bottom - radius + handle, left, bottom - radius);
    cairo_line_to(cr, left, top + radius);
    cairo_curve_to(cr, left, top + radius - handle, left + radius - handle, top, left + radius, top);
    cairo_close_path(cr);
}

void paint(cairo_t *cr, double width, double height, const Shape &rawShape, const Paint &rawPaint,
           double arrowOffset, double bandTop, double bandBottom) {
    const Shape shape = rawShape.normalized();
    const Paint style = rawPaint.normalized();
    const double cubicK = style.cubicK(shape);
    cairo_set_antialias(cr, CAIRO_ANTIALIAS_BEST);
    // A band clips all drawing to its rows; the continuous-arrow path also
    // sizes its light maps to them (plus two rows either side, which its
    // bilinear scale-up reads at the band's edges).
    const bool banded = bandBottom > bandTop;
    int rowTop = 0, rowCount = static_cast<int>(std::ceil(height));
    if (banded) {
        cairo_rectangle(cr, 0.0, bandTop, width, bandBottom - bandTop);
        cairo_clip(cr);
        rowTop = std::max(0, static_cast<int>(std::floor(bandTop)) - 2);
        rowCount = std::min(static_cast<int>(std::ceil(height)), static_cast<int>(std::ceil(bandBottom)) + 2) - rowTop;
    }

    appendPath(cr, width, height, shape.inset, shape, cubicK, arrowOffset);
    cairo_set_source_rgba(cr, style.fillRgb[0], style.fillRgb[1], style.fillRgb[2], style.fillOpacity);
    if (style.outline == OutlineStyle::Dual) {
        cairo_fill_preserve(cr);
        cairo_set_source_rgb(cr, style.outerRgb[0], style.outerRgb[1], style.outerRgb[2]);
        cairo_set_line_width(cr, 1.0);
        cairo_stroke(cr);
        appendPath(cr, width, height, shape.inset + 1.0, shape, cubicK, arrowOffset);
        cairo_set_source_rgba(cr, style.innerRgb[0], style.innerRgb[1], style.innerRgb[2], 0.2);
        cairo_set_line_width(cr, 1.0);
        cairo_stroke(cr);
        return;
    }

    cairo_fill(cr);
    const double bodyBottom = std::max(height - shape.arrowHeight - shape.inset, shape.inset);
    const double bodyRadius =
        std::max(std::min({shape.radius, (width - shape.inset * 2.0) / 2.0, (bodyBottom - shape.inset) / 2.0}), 0.0);
    const auto arrow = ArrowCurve::make(shape, std::max(width - shape.inset * 2.0, 0.0), bodyRadius);
    const GlassGeometry geometry{
        bodyBottom,
        arrow ? arrow->centerX(width, shape.inset, bodyRadius, arrowOffset) : width / 2.0,
        arrow ? arrow->extent() : 0.0,
        arrow ? arrow->shoulder : 0.0,
        arrow ? arrow->apexHeight : 0.0,
    };
    // Rim contours for continuousArrowLight: the outline with the pointer
    // shrinking as the inset grows, holding the body line in place. A flank's
    // inward offset reaches the tip after rising depth / sin(phi), phi being
    // the tip's half angle, so the pointer closes up at a depth of
    // A sin(phi) / (1 - sin(phi)); there the contours become the body line.
    const double pointerHalf = std::max(std::min(shape.arrowHalf, (width - shape.inset * 2.0) * 0.22), 0.5);
    const double sinPhi = pointerHalf / std::hypot(pointerHalf, shape.arrowHeight);
    const double closeDepth = std::clamp(shape.arrowHeight * sinPhi / std::max(1.0 - sinPhi, 1e-6),
                                         shape.arrowHeight, shape.arrowHeight * 4.0);
    const PathFn rimPath = [&](cairo_t *c, double inset) {
        const double depth = std::max(inset - shape.inset, 0.0);
        const double pointer = shape.arrowHeight * std::max(1.0 - depth / closeDepth, 0.0);
        Shape level = shape;
        level.arrowHeight = pointer;
        appendPath(c, width, height - (shape.arrowHeight - pointer), std::max(inset, shape.inset), level, cubicK,
                   arrowOffset);
    };
    const bool continuous = style.continuousArrowLight && arrow;
    // The ring's path, stroked at its width, and where the light begins: astride
    // the edge with the light half a ring in from it, or (ringInside) a band in
    // from the edge with the light starting where it ends.
    const double ringInset = style.ringInside ? shape.inset + style.glass.outerWidth / 2.0 : style.glass.outerWidth;
    const double innerEdge = style.ringInside ? shape.inset + style.glass.outerWidth
                                              : glassInnerEffectEdge(style.glass.outerWidth);
    // The glow's outermost band sits on the body line at the inner edge.
    const double glowLine = height - shape.arrowHeight - std::max(innerEdge, shape.inset);
    // The helper passes the requested radius (not the clamped body radius) to
    // its glass painter; keep that so small pills fade identically.
    drawGlassOutline(
        cr, width, height, shape.radius, geometry, style.glass, style.plateRules ? 0.005 : 0.05,
        [&](cairo_t *c, double inset) {
            appendPath(c, width, height, std::max(inset, shape.inset), shape, cubicK, arrowOffset);
        },
        [&](cairo_t *c, double inset) {
            appendBodyPath(c, width, height, std::max(inset, shape.inset), shape, cubicK);
        },
        continuous ? &rimPath : nullptr, glowLine, rowTop, rowCount, style.bellRim,
        BellShape{style.bellEnds, style.sideRim, style.sideRimMiddle, style.sideRimCurve, style.glowFalloff,
                  {style.lightRgba[0] * style.lightRgba[3], style.lightRgba[1] * style.lightRgba[3],
                   style.lightRgba[2] * style.lightRgba[3]},
                  style.pointerGlowFollowsOutline},
        innerEdge, ringInset);
}

void render(QImage &image, double width, double height, double scale, const Shape &shape,
            const Paint &style, double arrowOffset, int firstRow, int endRow) {
    const int w = std::max(1, static_cast<int>(std::ceil(width * scale)));
    const int fullRows = std::max(1, static_cast<int>(std::ceil(height * scale)));
    const bool banded = endRow > firstRow;
    firstRow = banded ? std::clamp(firstRow, 0, fullRows) : 0;
    endRow = banded ? std::clamp(endRow, firstRow, fullRows) : fullRows;
    const int h = std::max(1, endRow - firstRow);
    if (image.width() != w || image.height() != h || image.format() != QImage::Format_ARGB32_Premultiplied)
        image = QImage(w, h, QImage::Format_ARGB32_Premultiplied);
    image.fill(Qt::transparent);
    cairo_surface_t *surface = cairo_image_surface_create_for_data(
        image.bits(), CAIRO_FORMAT_ARGB32, w, h, static_cast<int>(image.bytesPerLine()));
    cairo_t *cr = cairo_create(surface);
    cairo_translate(cr, 0.0, -firstRow);
    cairo_scale(cr, scale, scale);
    if (banded) paint(cr, width, height, shape, style, arrowOffset, firstRow / scale, endRow / scale);
    else paint(cr, width, height, shape, style, arrowOffset);
    cairo_destroy(cr);
    cairo_surface_flush(surface);
    cairo_surface_destroy(surface);
}

} // namespace tooltip
