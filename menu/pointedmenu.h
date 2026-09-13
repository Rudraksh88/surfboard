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

// The same joint shoulder/tip flank budget and circular tip fillet as
// surfboard-tooltip.rs and thumbnailer/popup.qml. Insets deliberately remain
// 1/2px, including at the tip, so the shared screen-bottom anchor is exact.
inline Outline outline(QSizeF size, const Arrow &a, qreal radius, qreal rawCenter,
                       qreal inset = bodyInset)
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
    constexpr qreal kappa = 0.5522847498;
    const qreal hd = r * kappa;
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
                return m_kvantum
                    ? QProxyStyle::pixelMetric(metric, option, widget) + bodyInset
                    : frame.padding;
            }
            // Qt measures margins from the surface edge; our body's outline
            // sits inside it. Keep the theme's vertical clearance inside that
            // outline, in addition to the space reserved for the arrow.
            if (metric == PM_MenuVMargin)
                return frame.padding + bodyInset;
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
