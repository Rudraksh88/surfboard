#pragma once

#include <QApplication>
#include <QJsonObject>
#include <QMenu>
#include <QPainter>
#include <QPainterPath>
#include <QProxyStyle>
#include <QSettings>
#include <QStandardPaths>
#include <QStyleOption>

#include <algorithm>
#include <cmath>

namespace PointedMenu {

inline constexpr char property[] = "surfboardPointedMenu";
inline constexpr int bodyInset = 1;

// Where the root's body starts in its surface at `scale`, in logical pixels:
// the shadow margin and the body's inset, each on whole device pixels, as the
// root paints them (DockMenu::deviceBox). The blur effect's mask is measured
// from the surface by this inset, so it must be rounded at the scale the root
// is painted at -- the window's, which is fractional where the screen's is not
// -- or the mask misses the ring by up to half a device pixel.
inline qreal surfaceBodyInset(int shadowMargin, qreal scale)
{
    return (qRound(shadowMargin * scale) + std::max(1, qRound(bodyInset * scale))) / scale;
}

struct Arrow {
    qreal height = 8;
    qreal half = 6.3;
    qreal shoulder = 4;
    qreal tipRadius = 1.6;

    static Arrow fromJson(const QJsonObject &o)
    {
        const auto metric = [&o](const char *name, qreal fallback, qreal low) {
            const double value = o.value(QLatin1String(name)).toDouble(fallback);
            return std::clamp(std::isfinite(value) ? value : fallback, low, 32.0);
        };
        return {metric("height", 8, 0), metric("half", 6.3, 0.5),
                metric("shoulder", 4, 0), metric("tipRadius", 1.6, 0)};
    }
};

struct Outline {
    QPainterPath path;
    qreal center;
    qreal arrowExtent;
};

// A circle's cubic corner handle; a larger k is the dock's squircle.
inline constexpr qreal circleK = 0.5522847498;

// The superellipse exponent the blur effect masks a corner with for a cubic
// corner of handle k (their midpoints meet), as the dock maps its plate's k
// and Kvantum its "menu_squircle_k". 2 for a circle.
inline qreal squircleExponent(qreal k)
{
    const qreal mid = (4 + 3 * k) / 8;
    return mid <= 0.7072 ? 2.0 : std::min(8.0, -std::log(2.0) / std::log(mid));
}

// The same joint shoulder/tip flank budget and circular tip fillet as
// surfboard-tooltip.rs and thumbnailer/popup.qml. Insets deliberately remain
// 1/2px, including at the tip, so the shared screen-bottom anchor is exact.
// Corners take the theme's squircle handle `k` (tooltippaint's appendPath).
inline Outline outline(QSizeF size, const Arrow &a, qreal radius, qreal rawCenter,
                       qreal inset = bodyInset, qreal k = circleK)
{
    const qreal left = inset, top = inset;
    const qreal right = std::max(left, size.width() - inset);
    const qreal bottom = std::max(top, size.height() - a.height - inset);
    const qreal r = std::clamp(radius, 0.0, std::min((right - left) / 2, (bottom - top) / 2));
    const qreal half = std::min(a.half, (right - left) * 0.22);
    const qreal flank = std::hypot(half, a.height);
    const qreal wantedShoulder = std::min(a.shoulder,
        std::max(0.0, (right - left) / 2 - r - half - 2));
    const qreal budget = flank * 0.98;
    const qreal tip = std::min(a.tipRadius,
        std::max(0.0, budget - std::min(wantedShoulder, budget * 0.125)));
    const qreal shoulder = std::min(wantedShoulder, std::max(0.0, budget - tip));
    const qreal extent = a.height > 0 ? half + shoulder : 0;
    const qreal low = left + r + extent + 2, high = right - r - extent - 2;
    const qreal cx = low <= high ? std::clamp(rawCenter, low, high) : (left + right) / 2;
    const qreal hd = r * k;
    QPainterPath p;
    p.moveTo(left + r, top);
    p.lineTo(right - r, top);
    p.cubicTo(right - r + hd, top, right, top + r - hd, right, top + r);
    p.lineTo(right, bottom - r);
    p.cubicTo(right, bottom - r + hd, right - r + hd, bottom, right - r, bottom);
    if (a.height > 0 && flank > 0) {
        const qreal ux = -half / flank, uy = a.height / flank;
        const qreal control = 4.0 / 3 * tip * half / a.height
            * std::tan(std::atan2(a.height, half) / 4);
        const qreal apex = bottom + std::max(0.0, a.height - (flank - half) / a.height * tip);
        const qreal sx = cx + half + ux * shoulder, sy = bottom + uy * shoulder;
        const qreal tx = cx - ux * tip, ty = size.height() - inset - uy * tip;
        p.lineTo(cx + extent, bottom);
        p.cubicTo(cx + half + shoulder / 3, bottom,
                  cx + half + ux * shoulder / 3, bottom + uy * shoulder / 3, sx, sy);
        p.lineTo(tx, ty);
        p.cubicTo(tx + ux * control, ty + uy * control, cx + control, apex, cx, apex);
        p.cubicTo(cx - control, apex, 2 * cx - (tx + ux * control), ty + uy * control,
                  2 * cx - tx, ty);
        p.lineTo(2 * cx - sx, sy);
        p.cubicTo(cx - half - ux * shoulder / 3, bottom + uy * shoulder / 3,
                  cx - half - shoulder / 3, bottom, cx - extent, bottom);
    }
    p.lineTo(left + r, bottom);
    p.cubicTo(left + r - hd, bottom, left, bottom - r + hd, left, bottom - r);
    p.lineTo(left, top + r);
    p.cubicTo(left, top + r - hd, left + r - hd, top, left + r, top);
    p.closeSubpath();
    return {p, cx, extent};
}

// The input mask follows the painted path. Blur uses a coarse body + arrow
// region instead: Better Blur DX recognises this on root menu surfaces and
// replaces its integer boundary with the antialiased pointed mask. Keep the
// entire surface bounds so the arrow band never shifts the body's corners.
inline QRegion blurMetadata(QSize size, const Arrow &arrow, const Outline &shape)
{
    const int band = std::clamp(static_cast<int>(std::ceil(arrow.height)), 1,
                              std::max(1, size.height() - 1));
    const int bodyHeight = size.height() - band;
    const QRect body(0, 0, size.width(), bodyHeight);
    // An even width encodes an integer centre, odd encodes a half-pixel one.
    const int twiceCenter = qRound(shape.center * 2);
    const int half = static_cast<int>(std::ceil(shape.arrowExtent)) + 2;
    const QRect tip((twiceCenter - (2 * half + (twiceCenter & 1))) / 2,
                    bodyHeight, 2 * half + (twiceCenter & 1), band);
    return QRegion(body).united(QRegion(tip).intersected(QRect(QPoint(), size)));
}

struct Frame {
    QColor fill = QColor(0, 0, 0, 128);
    QColor outer = QColor(0, 0, 0, 128);
    QColor inner = QColor(255, 255, 255, 51);
    qreal outerWidth = 1;
    qreal innerWidth = 0.8;
    qreal radius = 10;
    int padding = 8;
    // "menu_squircle_k": the corners' cubic handle, a circle by default.
    qreal k = circleK;
    // "menu_outline_style=glass": the body is painted as Kvantum paints a
    // glass menu, with the dock's own glass painter (tooltippaint), from the
    // theme's "menu_glass_*" keys; defaults are Kvantum's. The ring is the
    // outer outline: its width, and its colour's alpha as its opacity.
    bool glass = false;
    qreal glowDepth = 30.7, glowLight = 0.04, glowFalloff = 2.5;
    qreal rimDepth = 1, rimLight = 0.328;
    qreal sideRim = 0.35, sideRimMiddle = 0.15, sideRimCurve = 1;
    qreal bellEnds = 0.7;
    qreal outerCenterStrength = 0.45, outerCornerReach = 0.3;
    QColor light = Qt::white;
    // Kvantum's rendered menu shadow ("menu_shadow_*"), with its clamps: the
    // root reserves a margin round its body and casts the same shadow into
    // it -- the margin Kvantum reserves inside every menu surface, or, when
    // the compositor draws Kvantum's shadows outside its menus, as far as the
    // shadow reaches (see fromTheme). Zero when the theme has no rendered
    // shadow (SVG shadows, shadowless popups).
    int shadowDepth = 0;
    int shadowRadius = 0;
    int shadowX = 0, shadowY = 0;
    QColor shadowColor = QColor(0, 0, 0, 128);

    // Rancho's custom menu frame uses CSS #RRGGBBAA colors. Reuse its active
    // Kvantum theme values; themes without these extensions use popup defaults.
    static Frame fromTheme()
    {
        Frame frame;
        if (!QApplication::style()->objectName().contains(QLatin1String("kvantum"), Qt::CaseInsensitive))
            return frame;
        const QString selectorPath = QStandardPaths::locate(QStandardPaths::GenericConfigLocation,
            QStringLiteral("Kvantum/kvantum.kvconfig"));
        if (selectorPath.isEmpty())
            return frame;
        QSettings selector(selectorPath, QSettings::IniFormat);
        const QString theme = selector.value(QStringLiteral("theme")).toString();
        if (theme.isEmpty() || theme.contains(QLatin1Char('/')))
            return frame;
        const QString relative = QStringLiteral("Kvantum/%1/%1.kvconfig").arg(theme);
        QString path = QStandardPaths::locate(QStandardPaths::GenericConfigLocation, relative);
        if (path.isEmpty())
            path = QStandardPaths::locate(QStandardPaths::GenericDataLocation, relative);
        if (path.isEmpty())
            return frame;
        QSettings settings(path, QSettings::IniFormat);
        settings.beginGroup(QStringLiteral("General"));
        const auto color = [&settings](const char *key, QColor fallback) {
            QString value = settings.value(QLatin1String(key)).toString();
            if (value.size() == 9 && value.startsWith(QLatin1Char('#')))
                value = QLatin1Char('#') + value.right(2) + value.mid(1, 6);
            const QColor result(value);
            return result.isValid() ? result : fallback;
        };
        const auto metric = [&settings](const char *key, qreal fallback, qreal high) {
            bool ok = false;
            const qreal value = settings.value(QLatin1String(key)).toDouble(&ok);
            return ok && std::isfinite(value) ? std::clamp(value, 0.0, high) : fallback;
        };
        frame.fill = color("menu_background_color", frame.fill);
        frame.outer = color("menu_outline_color", frame.outer);
        frame.inner = color("menu_inner_outline_color", frame.inner);
        frame.outerWidth = metric("menu_outline_width", frame.outerWidth, 4);
        frame.innerWidth = metric("menu_inner_outline_width", frame.innerWidth, 4);
        frame.radius = metric("menu_radius", frame.radius, 64);
        frame.padding = std::max(4, qRound(metric("menu_top_inset", frame.padding, 32)));
        frame.k = std::clamp(metric("menu_squircle_k", frame.k, 0.95), circleK, 0.95);
        frame.glass = settings.value(QStringLiteral("menu_outline_style")).toString().trimmed()
                          .compare(QLatin1String("glass"), Qt::CaseInsensitive) == 0;
        frame.glowDepth = metric("menu_glass_glow_depth", frame.glowDepth, 64);
        frame.glowLight = metric("menu_glass_glow_light", frame.glowLight, 1);
        frame.glowFalloff = metric("menu_glass_glow_falloff", frame.glowFalloff, 16);
        frame.rimDepth = metric("menu_glass_rim_depth", frame.rimDepth, 12);
        frame.rimLight = metric("menu_glass_rim_light", frame.rimLight, 1);
        frame.sideRim = metric("menu_glass_side_rim", frame.sideRim, 1);
        frame.sideRimMiddle = metric("menu_glass_side_rim_middle", frame.sideRimMiddle, 1);
        frame.sideRimCurve = std::max(0.1, metric("menu_glass_side_rim_curve", frame.sideRimCurve, 8));
        frame.bellEnds = metric("menu_glass_bell_ends", frame.bellEnds, 1);
        frame.outerCenterStrength = metric("menu_glass_outer_center_strength", frame.outerCenterStrength, 1);
        frame.outerCornerReach = metric("menu_glass_outer_corner_reach", frame.outerCornerReach, 1);
        frame.light = color("menu_glass_color", frame.light);
        // As ThemeConfig::getCompositeSpec(): the radius within the depth,
        // the offsets within what the radius leaves of it -- or, when
        // Kvantum's menus have their shadows drawn by the compositor
        // ("menu_shadow_compositor"), within the depth alone.
        const bool composite = settings.value(QStringLiteral("composite")).toBool();
        const bool shadowless = settings.value(QStringLiteral("shadowless_popup")).toBool();
        const bool compositor = settings.value(QStringLiteral("menu_shadow_compositor")).toBool();
        const int depth = std::max(0, settings.value(QStringLiteral("menu_shadow_depth")).toInt());
        const int radius = std::clamp(settings.value(QStringLiteral("menu_shadow_radius")).toInt(), 0, depth);
        if (composite && !shadowless && radius > 0) {
            const int room = compositor ? depth : depth - radius;
            frame.shadowRadius = radius;
            frame.shadowX = std::clamp(settings.value(QStringLiteral("menu_shadow_x_offset")).toInt(), -room, room);
            frame.shadowY = std::clamp(settings.value(QStringLiteral("menu_shadow_y_offset")).toInt(), -room, room);
            // The root still casts its shadow into a margin of its own surface
            // (it follows the pointer, which compositor shadow tiles can't),
            // as deep as the shadow reaches: the depth, or, with offsets that
            // may take all of it, the blur and the larger offset.
            frame.shadowDepth = compositor
                ? radius + std::max(std::abs(frame.shadowX), std::abs(frame.shadowY))
                : depth;
            frame.shadowColor = color("menu_shadow_color", frame.shadowColor);
        }
        return frame;
    }
};

// Installed once in this helper, owning its native base style. Only the marked
// root replaces its panel. Rows, checks, submenus and all other widgets continue
// through the base QStyle; no global Qt/Kvantum installation is changed.
class Style : public QProxyStyle
{
public:
    Style(QStyle *base, Frame frame) : QProxyStyle(base), frame(frame),
        m_kvantum(base->objectName().contains(QLatin1String("kvantum"), Qt::CaseInsensitive)) {}
    const Frame frame;

    static bool pointed(const QWidget *w) { return w && w->property(PointedMenu::property).toBool(); }

    using QProxyStyle::polish;
    void polish(QWidget *widget) override
    {
        // This root is an independent layer surface with our own frame. Tell
        // Kvantum to use its detached-menu geometry: otherwise separator and
        // hover painting restore its native outline at the old shadow inset,
        // leaving vertical border fragments inside our shadow-free body.
        // The X11 hint does not change the Wayland layer-shell window type.
        if (pointed(widget))
            widget->setAttribute(Qt::WA_X11NetWmWindowTypeMenu);
        QProxyStyle::polish(widget);
    }

    int pixelMetric(PixelMetric metric, const QStyleOption *option = nullptr,
                    const QWidget *widget = nullptr) const override
    {
        if (pointed(widget)) {
            if (metric == PM_MenuPanelWidth)
                return 0;
            if (metric == PM_MenuHMargin) {
                // Kvantum's side margin is independent of its top inset.
                // polish() selects its shadow-free geometry; measure that
                // margin inside our body's inset, as for vertical clearance.
                return (m_kvantum
                    ? QProxyStyle::pixelMetric(metric, option, widget) + bodyInset
                    : frame.padding) + frame.shadowDepth;
            }
            // Qt measures margins from the surface edge; our body's outline
            // sits inside it. Keep the theme's vertical clearance inside that
            // outline, in addition to the space reserved for the arrow.
            if (metric == PM_MenuVMargin)
                return frame.padding + bodyInset + frame.shadowDepth;
        }
        return QProxyStyle::pixelMetric(metric, option, widget);
    }

    int styleHint(StyleHint hint, const QStyleOption *option = nullptr,
                  const QWidget *widget = nullptr, QStyleHintReturn *data = nullptr) const override
    {
        if (pointed(widget) && hint == SH_Menu_Mask)
            return 0;
        return QProxyStyle::styleHint(hint, option, widget, data);
    }

    void drawPrimitive(PrimitiveElement element, const QStyleOption *option, QPainter *painter,
                       const QWidget *widget = nullptr) const override
    {
        if (pointed(widget) && (element == PE_PanelMenu || element == PE_FrameMenu))
            return; // DockMenu paints one continuous body + arrow before its items.
        QProxyStyle::drawPrimitive(element, option, painter, widget);
    }

    void drawControl(ControlElement element, const QStyleOption *option, QPainter *painter,
                     const QWidget *widget = nullptr) const override
    {
        if (pointed(widget) && element == CE_MenuEmptyArea)
            return;
        QProxyStyle::drawControl(element, option, painter, widget);
    }

private:
    const bool m_kvantum;
};

} // namespace PointedMenu
