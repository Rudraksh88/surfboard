#pragma once

#include <QColor>
#include <QImage>
#include <QMargins>
#include <QPainterPath>
#include <QPointF>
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

// The shadow texture, 1 px per logical px as the decoration's (KWin scales
// both), with the window's squircle (`radius`, `k`) cut out, and the padding
// that places it: the texture's edges sit that far outside the window's.
struct Texture {
    QImage image;
    QMargins padding;
};
Texture render(const Params &params, const QColor &color, qreal strength, qreal radius, qreal k);

// The texture in eight tiles about a 1 x 1 centre, as KWin slices a
// decoration's shadow (an inner shadow rect of 1 x 1 at the centre): the
// corners whole, the edges one px thick, for KWin to stretch.
struct Tiles {
    QImage topLeft, top, topRight, right, bottomRight, bottom, bottomLeft, left;
};
Tiles split(const QImage &image);

}
