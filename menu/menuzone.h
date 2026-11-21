#pragma once

// Tooltip obstruction: the dock hides the tooltips an open menu covers, as it
// does for an open stack. Every visible menu surface (root and submenus) whose
// painted body reaches down into the tooltip band contributes its horizontal
// span, in px from the screen centre; the dock drops the tooltips within its
// clearance of any span. docs/context-menu.md, "Tooltips beside an open menu".

#include <QJsonArray>
#include <QList>
#include <QMargins>
#include <QProxyStyle>
#include <QRect>
#include <QSize>
#include <QStyle>
#include <QWidget>

namespace MenuZone {

// `bodies` are on-screen rects (top-left origin) of what each surface paints.
// `bandTop` is the top of the tooltip band as a distance from the screen
// bottom; a body whose bottom edge sits at or above it clears the band.
inline QJsonArray spans(const QList<QRect> &bodies, QSize screen, double bandTop)
{
    QJsonArray out;
    const double centre = screen.width() / 2.0;
    for (const QRect &body : bodies) {
        if (body.isEmpty() || screen.height() - (body.y() + body.height()) >= bandTop)
            continue;
        out.append(QJsonArray{body.x() - centre, body.x() + body.width() - centre});
    }
    return out;
}

// Kvantum paints a menu's shadow inside its surface and publishes the widths
// (left, top, right, bottom) as the style's `menu_shadow` property. The
// pointed root reserves its own (DockMenu::shadowMargin); other styles
// publish nothing.
inline QMargins shadow(const QWidget *menu)
{
    const QStyle *style = menu->style();
    if (const auto *proxy = qobject_cast<const QProxyStyle *>(style))
        style = proxy->baseStyle();
    const QList<int> widths = style->property("menu_shadow").value<QList<int>>();
    if (widths.size() != 4)
        return {};
    return QMargins(widths[0], widths[1], widths[2], widths[3]);
}

} // namespace MenuZone
