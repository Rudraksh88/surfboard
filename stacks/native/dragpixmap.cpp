#include "dragpixmap.h"
#include <QDir>
#include <QIcon>
#include <QImageReader>
#include <QPainter>
#include <QtConcurrent/QtConcurrentMap>
#include <algorithm>
#include <numeric>

namespace {
// A cached preview in device pixels, fitted to a square of `side` of them;
// null without one. Safe off the GUI thread.
QImage previewImage(const QUrl &preview, int side) {
    if (!preview.isLocalFile()) return {};
    QImageReader reader(preview.toLocalFile());
    const auto dimensions = reader.size();
    if (!dimensions.isValid() || dimensions.width() > 256 || dimensions.height() > 256) return {};
    reader.setScaledSize(dimensions.scaled(side, side, Qt::KeepAspectRatio));
    return reader.read();
}

// An item's icon the same way; a missing launcher icon reads as a program.
QImage iconImage(const QString &name, int side) {
    auto icon = QDir::isAbsolutePath(name) ? QIcon(name) : QIcon::fromTheme(name);
    if (icon.isNull()) icon = QIcon::fromTheme(QStringLiteral("application-x-executable"));
    return icon.pixmap(QSize(side, side)).toImage();
}
}

QPixmap DragPixmap::single(const QString &icon, const QUrl &preview, qreal dpr) {
    const int side = qRound(64 * dpr);
    auto image = previewImage(preview, side);
    if (image.isNull()) image = iconImage(icon, side);
    auto pixmap = QPixmap::fromImage(image);
    pixmap.setDevicePixelRatio(dpr);
    return pixmap;
}

DragPixmap::Layout DragPixmap::layoutFor(qsizetype count) {
    Layout layout{3, 1, 32};
    if (count > 16) layout = {5, 1, 16};
    else if (count > 9) layout = {4, 1, 22};
    const int items = int(std::max<qsizetype>(1, count));
    layout.columns = std::min(layout.columns, items);
    layout.rows = std::min(layout.columns, (items + layout.columns - 1) / layout.columns);
    return layout;
}

QPixmap DragPixmap::grid(const QStringList &icons, const QList<QUrl> &previews, qreal dpr) {
    const auto layout = layoutFor(icons.size());
    // Laid out on whole device pixels, so each image stays crisp.
    const int cell = qRound(layout.size * dpr);
    const int step = cell + std::max(1, qRound(dpr));
    QImage canvas(layout.columns * step - (step - cell), layout.rows * step - (step - cell),
        QImage::Format_ARGB32_Premultiplied);
    canvas.fill(Qt::transparent);
    QPainter painter(&canvas);
    const auto shown = std::min<qsizetype>(icons.size(), layout.columns * layout.rows);
    // Up to 25 previews at drag start: decoded in parallel, about 15 ms one
    // after another (2026-10-25). Icons are pixmaps, drawn on this thread.
    QList<int> indices(shown);
    std::iota(indices.begin(), indices.end(), 0);
    const auto decoded = QtConcurrent::blockingMapped(indices, [&previews, cell](int i) {
        return previewImage(previews.value(i), cell);
    });
    for (qsizetype i = 0; i < shown; ++i) {
        const auto image = decoded.at(i).isNull() ? iconImage(icons.at(i), cell) : decoded.at(i);
        const int x = int(i % layout.columns) * step + (cell - image.width()) / 2;
        const int y = int(i / layout.columns) * step + (cell - image.height()) / 2;
        painter.drawImage(QPoint(x, y), image);
    }
    painter.end();
    auto pixmap = QPixmap::fromImage(canvas);
    pixmap.setDevicePixelRatio(dpr);
    return pixmap;
}
