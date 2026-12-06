#include "shadowrecipe.h"
#include "boxshadowrenderer.h"

#include <KConfig>
#include <KConfigGroup>
#include <QPainter>
#include <climits>
#include <cmath>

namespace ShadowRecipe {

namespace {

// Breeze::Metrics::Shadow_Overlap: the shadow's box sits this far inside the
// window's edges.
constexpr int Overlap = 3;

QColor parseColor(const QString &text, const QColor &fallback)
{
    const QString trimmed = text.trimmed();
    if (trimmed.isEmpty())
        return fallback;
    // KConfig writes colours as "r,g,b" or "r,g,b,a" (KConfigGui), or a name.
    const QStringList parts = trimmed.split(QLatin1Char(','));
    if (parts.size() == 3 || parts.size() == 4) {
        int values[4] = {0, 0, 0, 255};
        for (int i = 0; i < parts.size(); ++i) {
            bool ok = false;
            values[i] = parts.at(i).trimmed().toInt(&ok);
            if (!ok)
                return fallback;
        }
        return QColor(qBound(0, values[0], 255), qBound(0, values[1], 255), qBound(0, values[2], 255), qBound(0, values[3], 255));
    }
    const QColor named = QColor::fromString(trimmed);
    return named.isValid() ? named : fallback;
}

QPointF lerp(const QPointF &a, const QPointF &b, qreal t)
{
    return a + (b - a) * t;
}

qreal lerp(qreal a, qreal b, qreal t)
{
    return a + (b - a) * t;
}

// The renderer's canvas for a box, and the padding that places the window in
// it (breezedecoration.cpp buildShadow: the box sits Overlap px inside the
// window and the whole shadow `offset` from it).
struct Layout {
    QRect outer;
    QMargins padding;
};

Layout layout(const Params &p, const QSize &box)
{
    QSizeF canvas;
    for (const One &shadow : {p.shadow1, p.shadow2})
        canvas = canvas.expandedTo(Breeze::BoxShadowRenderer::calculateMinimumShadowTextureSize(box, shadow.radius, shadow.offset));
    const QRect outerRect(QPoint(0, 0), canvas.toSize());
    QRect boxRect(QPoint(0, 0), box);
    boxRect.moveCenter(outerRect.center());
    return {outerRect,
            QMargins(int(std::ceil(boxRect.left() - outerRect.left() - Overlap - p.offset.x())),
                     int(std::ceil(boxRect.top() - outerRect.top() - Overlap - p.offset.y())),
                     int(std::ceil(outerRect.right() - boxRect.right() - Overlap + p.offset.x())),
                     int(std::ceil(outerRect.bottom() - boxRect.bottom() - Overlap + p.offset.y())))};
}

// Along one axis of a layout (the texture's `size`, its padding before and
// after the window, the box's centre texel): the centre tile whose distances
// to both of the window's edges are multiples of `grid`, nearest the box's
// centre (`miss` px from it). It is 1 px, as the decoration's, where the
// window's span allows, else up to `grid` px: KWin stretches it along the
// edge either way, and near the centre the edge's profile is the same.
struct Run {
    int start = 0;
    int width = 1;
    int miss = INT_MAX;
};

Run gridRun(int size, int before, int after, int centre, int grid)
{
    const int end = size - after;
    const int first = before + (centre - before) / grid * grid;
    Run best;
    for (const int start : {first, first + grid}) {
        const int width = (end - start - 1) % grid + 1;
        if (end - start < width)
            continue;
        const int miss = centre < start ? start - centre : qMax(0, centre - (start + width - 1));
        if (miss < best.miss)
            best = {start, width, miss};
    }
    return best;
}

}

int gridFor(qreal devicePixelRatio)
{
    if (!(devicePixelRatio > 0))
        return 1;
    for (int n = 1; n <= 20; ++n) {
        const qreal device = n * devicePixelRatio;
        if (std::abs(device - std::round(device)) < 1e-3)
            return n;
    }
    return 1;
}

Params params(Size size)
{
    // breezedecoration.cpp s_shadowParams
    switch (size) {
    case Size::None:
        return {};
    case Size::Small:
        return {QPointF(0, 4), {QPointF(0, 0), 16, 1}, {QPointF(0, -2), 8, 0.4}};
    case Size::Medium:
        return {QPointF(0, 8), {QPointF(0, 0), 32, 0.9}, {QPointF(0, -4), 16, 0.3}};
    case Size::Large:
        return {QPointF(0, 12), {QPointF(0, 0), 48, 0.8}, {QPointF(0, -6), 24, 0.2}};
    case Size::VeryLarge:
        return {QPointF(0, 16), {QPointF(0, 0), 64, 0.7}, {QPointF(0, -8), 32, 0.1}};
    }
    return params(Size::Large);
}

Params interpolate(const Params &from, const Params &to, qreal progress)
{
    auto one = [progress](const One &a, const One &b) {
        return One{lerp(a.offset, b.offset, progress), lerp(a.radius, b.radius, progress), lerp(a.opacity, b.opacity, progress)};
    };
    return {lerp(from.offset, to.offset, progress), one(from.shadow1, to.shadow1), one(from.shadow2, to.shadow2)};
}

Size sizeFromName(const QString &name, Size fallback)
{
    QString base = name.trimmed();
    if (base.endsWith(QLatin1String("InactiveWindows")))
        base.chop(int(qstrlen("InactiveWindows")));
    if (base == QLatin1String("ShadowNone"))
        return Size::None;
    if (base == QLatin1String("ShadowSmall"))
        return Size::Small;
    if (base == QLatin1String("ShadowMedium"))
        return Size::Medium;
    if (base == QLatin1String("ShadowLarge"))
        return Size::Large;
    if (base == QLatin1String("ShadowVeryLarge"))
        return Size::VeryLarge;
    return fallback;
}

Settings readSettings()
{
    const KConfig kwin(QStringLiteral("kwinrc"), KConfig::NoGlobals);
    const QString library = KConfigGroup(&kwin, QStringLiteral("org.kde.kdecoration2"))
                                .readEntry("library", QStringLiteral("org.kde.breeze"));
    const bool sierra = library == QLatin1String("sierrabreezeenhanced");
    const KConfig rc(sierra ? QStringLiteral("sierrabreezeenhancedrc") : QStringLiteral("breezerc"), KConfig::NoGlobals);
    const KConfigGroup common(&rc, QStringLiteral("Common"));
    const KConfigGroup windeco(&rc, QStringLiteral("Windeco"));

    // The kcfg's bounds and defaults (strength 25 to 255).
    Settings s;
    s.active = sizeFromName(common.readEntry("ShadowSize", QString()), Size::Large);
    s.activeStrength = qBound(25, common.readEntry("ShadowStrength", 255), 255);
    s.activeColor = parseColor(common.readEntry("ShadowColor", QString()), Qt::black);
    if (sierra) {
        s.specificInactive = common.readEntry("SpecificShadowsInactiveWindows", false);
        s.inactive = sizeFromName(common.readEntry("ShadowSizeInactiveWindows", QString()), Size::Large);
        s.inactiveStrength = qBound(25, common.readEntry("ShadowStrengthInactiveWindows", 255), 255);
        s.inactiveColor = parseColor(common.readEntry("ShadowColorInactiveWindows", QString()), Qt::black);
    }
    s.animations = windeco.readEntry("AnimationsEnabled", true);
    s.durationMs = qMax(0, windeco.readEntry("AnimationsDuration", 150));
    return s;
}

Params paramsAt(const Settings &settings, qreal progress, QColor *color, qreal *strength)
{
    const qreal activeStrength = settings.activeStrength / 255.0;
    if (!settings.specificInactive) {
        *color = settings.activeColor;
        *strength = activeStrength;
        return params(settings.active);
    }
    const qreal t = qBound(0.0, progress, 1.0);
    const QColor a = settings.inactiveColor, b = settings.activeColor;
    *color = QColor::fromRgbF(float(lerp(a.redF(), b.redF(), t)), float(lerp(a.greenF(), b.greenF(), t)),
                              float(lerp(a.blueF(), b.blueF(), t)), float(lerp(a.alphaF(), b.alphaF(), t)));
    *strength = lerp(settings.inactiveStrength / 255.0, activeStrength, t);
    return interpolate(params(settings.inactive), params(settings.active), t);
}

QPainterPath squircle(const QRectF &rect, qreal radius, qreal k)
{
    // lib/squircle.mjs squirclePath, every corner rounded
    const qreal r = qBound(0.0, radius, qMin(rect.width(), rect.height()) / 2);
    const qreal left = rect.left(), top = rect.top(), right = rect.right(), bottom = rect.bottom();
    const qreal h = k * r;
    QPainterPath path;
    path.moveTo(left + r, top);
    path.lineTo(right - r, top);
    path.cubicTo(right - r + h, top, right, top + r - h, right, top + r);
    path.lineTo(right, bottom - r);
    path.cubicTo(right, bottom - r + h, right - r + h, bottom, right - r, bottom);
    path.lineTo(left + r, bottom);
    path.cubicTo(left + r - h, bottom, left, bottom - r + h, left, bottom - r);
    path.lineTo(left, top + r);
    path.cubicTo(left, top + r - h, left + r - h, top, left + r, top);
    path.closeSubpath();
    return path;
}

Texture render(const Params &p, const QColor &color, qreal strength, qreal radius, qreal k, int grid)
{
    if (p.isNone())
        return {};
    grid = qMax(1, grid);
    const qreal bounded = qBound(0.0, strength, 1.0);
    auto withOpacity = [&color](qreal opacity) {
        QColor c(color);
        c.setAlphaF(float(qBound(0.0, opacity, 1.0)));
        return c;
    };

    // The decoration sizes its box from 2 x smallSpacing x the radius, several
    // times what the blur needs; the shadow is the same in any box at least
    // the blur's minimum (upstream Breeze uses the minimum), which keeps the
    // texture about 250 px square instead of 850. The box must also hold the
    // window's corners on either side of the tiles' centre, the shadow's
    // offset included, and the centre's slack on the grid.
    const int corner = 2 * int(std::ceil(radius + std::abs(p.offset.x()) + std::abs(p.offset.y()) + Overlap + (grid - 1))) + 1;
    const QSize minimum = Breeze::BoxShadowRenderer::calculateMinimumBoxSize(int(std::ceil(p.shadow1.radius)))
                              .expandedTo(Breeze::BoxShadowRenderer::calculateMinimumBoxSize(int(std::ceil(p.shadow2.radius))))
                              .expandedTo(QSize(corner, corner));

    // On a grid (gridFor) every offset KWin places a tile at must be a
    // multiple of it: the padding, made up below with a transparent margin,
    // and the corner tiles' sizes, which the centre tile decides (gridRun).
    // The box grows by whole pairs of px (the renderer centres odd and even
    // boxes half a px apart, and blurs square boxes only) until that tile
    // holds the box's centre, or comes nearest it.
    QSize box = minimum;
    Run runX, runY;
    for (int extra = 0; extra < 2 * grid; extra += 2) {
        const Layout l = layout(p, minimum + QSize(extra, extra));
        const QPoint middle = l.outer.center();
        const Run x = gridRun(l.outer.width(), l.padding.left(), l.padding.right(), middle.x(), grid);
        const Run y = gridRun(l.outer.height(), l.padding.top(), l.padding.bottom(), middle.y(), grid);
        if (extra == 0 || qint64(x.miss) + y.miss < qint64(runX.miss) + runY.miss) {
            runX = x;
            runY = y;
            box = minimum + QSize(extra, extra);
        }
    }
    const Layout l = layout(p, box);
    const auto toGrid = [grid](int padding) { return (grid - padding % grid) % grid; };
    const QMargins margin(toGrid(l.padding.left()), toGrid(l.padding.top()), toGrid(l.padding.right()), toGrid(l.padding.bottom()));

    Breeze::BoxShadowRenderer renderer;
    renderer.setBorderRadius(radius);
    renderer.setBoxSize(box);
    renderer.addShadow(p.shadow1.offset, p.shadow1.radius, withOpacity(p.shadow1.opacity * bounded));
    renderer.addShadow(p.shadow2.offset, p.shadow2.radius, withOpacity(p.shadow2.opacity * bounded));
    QImage image = renderer.render();
    if (!margin.isNull()) {
        QImage framed(image.size().grownBy(margin), QImage::Format_ARGB32_Premultiplied);
        framed.fill(Qt::transparent);
        QPainter painter(&framed);
        painter.setCompositionMode(QPainter::CompositionMode_Source);
        painter.drawImage(margin.left(), margin.top(), image);
        painter.end();
        image = framed;
    }
    const QMargins padding = l.padding + margin;
    const QRect innerRect = image.rect() - padding;

    // The window's own squircle cut out (the decoration cuts its rounded
    // rect): the window is translucent, and nothing of the shadow may show
    // through it.
    QPainter painter(&image);
    painter.setRenderHint(QPainter::Antialiasing);
    painter.setCompositionMode(QPainter::CompositionMode_DestinationOut);
    painter.fillPath(squircle(QRectF(innerRect), radius, k), Qt::black);
    painter.end();
    return {image, padding, QRect(runX.start + margin.left(), runY.start + margin.top(), runX.width, runY.width)};
}

Tiles split(const QImage &image, const QRect &centre)
{
    if (image.isNull())
        return {};
    // KDecoration3::DecorationShadow's geometries for an inner shadow rect
    // (1 x 1 at the image's centre for the decoration)
    const QRect inner = centre;
    const int w = image.width(), h = image.height();
    const int l = inner.left(), t = inner.top();
    const int r = l + inner.width(), b = t + inner.height();
    Tiles tiles;
    tiles.topLeft = image.copy(0, 0, l, t);
    tiles.top = image.copy(l, 0, inner.width(), t);
    tiles.topRight = image.copy(r, 0, w - r, t);
    tiles.right = image.copy(r, t, w - r, inner.height());
    tiles.bottomRight = image.copy(r, b, w - r, h - b);
    tiles.bottom = image.copy(l, b, inner.width(), h - b);
    tiles.bottomLeft = image.copy(0, b, l, h - b);
    tiles.left = image.copy(0, t, l, inner.height());
    return tiles;
}

}
