#pragma once

#include <QColor>
#include <QImage>
#include <QMargins>
#include <QPainterPath>
#include <QPointF>
#include <QRect>
#include <QRectF>

// The window decoration's drop shadow, as the user's Sierra Breeze Enhanced
// draws it (breezedecoration.cpp buildShadow, which is Breeze's): two box
// shadows of a rounded box, blurred by Breeze's BoxShadowRenderer, the
// window's own shape cut out of them, sliced into the eight tiles a
// compositor shadow takes (docs/settings-window-shadow.md). WindowShadow hands
// them to KWin for Settings, which has no decoration of its own.
namespace ShadowRecipe {

enum class Size { None, Small, Medium, Large, VeryLarge };

struct One {
    QPointF offset;
    qreal radius = 0;
    qreal opacity = 0;
};

// The decoration's table, per size: the whole shadow's offset and its two
// box shadows.
struct Params {
    QPointF offset;
    One shadow1;
    One shadow2;
    bool isNone() const { return qMax(shadow1.radius, shadow2.radius) <= 0; }
};

Params params(Size size);
// Linear, as the decoration's active/inactive transition frames.
Params interpolate(const Params &from, const Params &to, qreal progress);
// "ShadowVeryLarge", "ShadowSmallInactiveWindows", ...; `fallback` otherwise.
Size sizeFromName(const QString &name, Size fallback);

// What the decoration's settings say (its kcfg's defaults where unset).
struct Settings {
    Size active = Size::Large;
    int activeStrength = 255;
    QColor activeColor = Qt::black;
    // Inactive windows get their own shadow, and the switch animates.
    bool specificInactive = false;
    Size inactive = Size::Large;
    int inactiveStrength = 255;
    QColor inactiveColor = Qt::black;
    bool animations = true;
    int durationMs = 150;
};
// The active decoration's settings: Sierra Breeze Enhanced's rc when KWin
// runs it, else Breeze's (the same keys, no inactive shadow).
Settings readSettings();

// The decoration animates its switch in this many steps.
constexpr int TransitionFrames = 12;
// The settings' shadow `progress` of the way from inactive (0) to active (1).
Params paramsAt(const Settings &settings, qreal progress, QColor *color, qreal *strength);

// The window's corner: a cubic Bezier whose handles reach `k` of the radius
// along each side (Settings' lib/squircle.mjs), on every corner of `rect`.
QPainterPath squircle(const QRectF &rect, qreal radius, qreal k);

// KWin places each tile at its own offset from the window, in logical px,
// and rounds it to device pixels; an offset that is not a whole number of
// device px rounds away from the window's own edge (at 1.5 an odd one is half
// a pixel off: the whole shadow sat 0.5 px up and left, leaving a sliver of
// bare backdrop beside the left and top edges). The smallest number of
// logical px that is whole in device px at `devicePixelRatio` (2 at 1.5, 4 at
// 1.25, 1 at whole scales; KWin's scales step by 5 %, so at most 20).
int gridFor(qreal devicePixelRatio);

// The shadow texture, 1 px per logical px as the decoration's (KWin scales
// both), with the window's squircle (`radius`, `k`) cut out, the padding that
// places it (the texture's edges sit that far outside the window's), and the
// centre the tiles are sliced about (1 x 1 at the image's centre, as the
// decoration's). With a `grid` (gridFor), the padding and the corner tiles'
// sizes are multiples of it: the box grows a little, the texture gains a
// transparent margin, and the centre may be up to `grid` px wide, the
// shadow's profile the same.
struct Texture {
    QImage image;
    QMargins padding;
    QRect centre;
};
Texture render(const Params &params, const QColor &color, qreal strength, qreal radius, qreal k, int grid = 1);

// The texture in eight tiles about its centre, as KWin slices a
// decoration's shadow (an inner shadow rect of 1 x 1 at the centre): the
// corners whole, the edges as thick as the centre, for KWin to stretch.
struct Tiles {
    QImage topLeft, top, topRight, right, bottomRight, bottom, bottomLeft, left;
};
Tiles split(const QImage &image, const QRect &centre);

}
