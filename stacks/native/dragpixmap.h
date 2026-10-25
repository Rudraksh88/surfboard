#pragma once
#include <QList>
#include <QPixmap>
#include <QStringList>
#include <QUrl>

// Drag images for files leaving a stack. Only small cached previews are
// decoded (at most 256 px a side), never the files themselves; an item
// without one shows its icon, which may be a path rather than a theme name.
namespace DragPixmap {
// One item at 64 px.
QPixmap single(const QString &icon, const QUrl &preview, qreal dpr);
// Several, as Dolphin draws them (KFileItemListView::createDragPixmap): a
// grid of up to 3, 4 or 5 a row at 32, 22 or 16 px as the count passes 9 and
// 16, with no more rows than columns, one pixel apart.
struct Layout {
    int columns;
    int rows;
    int size;
};
Layout layoutFor(qsizetype count);
QPixmap grid(const QStringList &icons, const QList<QUrl> &previews, qreal dpr);
}
