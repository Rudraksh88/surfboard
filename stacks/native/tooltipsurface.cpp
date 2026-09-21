#include "tooltipsurface.h"
#include <QQuickWindow>
#include <QSGSimpleTextureNode>
#include <QSGTextureMaterial>
#include <QSGTexture>
#include <cmath>

TooltipSurface::TooltipSurface(QQuickItem *parent) : QQuickItem(parent) {
    setFlag(ItemHasContents);
    // Fan pills: the arrowless variant is the component default. The dock
    // tooltip and Grid supply their own arrow height.
    m_shape.arrowHeight = 0.0;
}

static QColor toColor(const double (&rgb)[3], double alpha) {
    return QColor::fromRgbF(rgb[0], rgb[1], rgb[2], alpha);
}

static bool assignRgb(double (&rgb)[3], const QColor &color) {
    const double next[3] = {color.redF(), color.greenF(), color.blueF()};
    bool changed = false;
    for (int i = 0; i < 3; ++i) {
        if (rgb[i] != next[i]) { rgb[i] = next[i]; changed = true; }
    }
    return changed;
}

QColor TooltipSurface::fillColor() const { return toColor(m_paint.fillRgb, m_paint.fillOpacity); }
QColor TooltipSurface::outerOutlineColor() const { return toColor(m_paint.outerRgb, 1.0); }
QColor TooltipSurface::innerOutlineColor() const { return toColor(m_paint.innerRgb, 1.0); }
QString TooltipSurface::outlineStyle() const {
    return m_paint.outline == tooltip::OutlineStyle::Glass ? QStringLiteral("glass") : QStringLiteral("dual");
}

void TooltipSurface::setArrowX(qreal v) {
    if (std::isnan(v) && std::isnan(m_arrowX)) return;
    if (v == m_arrowX) return;
    m_arrowX = v;
    invalidate();
}

void TooltipSurface::setFillColor(const QColor &color) {
    bool changed = assignRgb(m_paint.fillRgb, color);
    if (m_paint.fillOpacity != color.alphaF()) { m_paint.fillOpacity = color.alphaF(); changed = true; }
    if (changed) invalidate();
}

void TooltipSurface::setOutlineStyle(const QString &style) {
    // The helper treats any name other than "glass" as Dual.
    const auto next = style == QStringLiteral("glass") ? tooltip::OutlineStyle::Glass : tooltip::OutlineStyle::Dual;
    assign(m_paint.outline, next);
}

void TooltipSurface::setOuterOutlineColor(const QColor &color) {
    if (assignRgb(m_paint.outerRgb, color)) invalidate();
}

void TooltipSurface::setInnerOutlineColor(const QColor &color) {
    if (assignRgb(m_paint.innerRgb, color)) invalidate();
}

void TooltipSurface::invalidate() {
    m_dirty = true;
    emit styleChanged();
    update();
}

QImage TooltipSurface::renderImage(qreal scale) const {
    QImage image;
    const double offset = std::isnan(m_arrowX) ? 0.0 : m_arrowX - width() / 2.0;
    tooltip::render(image, width(), height(), scale, m_shape, m_paint, offset);
    return image;
}

void TooltipSurface::geometryChange(const QRectF &newGeometry, const QRectF &oldGeometry) {
    QQuickItem::geometryChange(newGeometry, oldGeometry);
    if (newGeometry.size() != oldGeometry.size()) { m_dirty = true; update(); }
}

void TooltipSurface::itemChange(ItemChange change, const ItemChangeData &value) {
    QQuickItem::itemChange(change, value);
    if (change == ItemDevicePixelRatioHasChanged || change == ItemSceneChange) { m_dirty = true; update(); }
}

QSGNode *TooltipSurface::updatePaintNode(QSGNode *old, UpdatePaintNodeData *) {
    auto *node = static_cast<QSGSimpleTextureNode *>(old);
    if (width() <= 0 || height() <= 0 || !window()) {
        delete node;
        return nullptr;
    }
    if (!node) {
        node = new QSGSimpleTextureNode;
        node->setOwnsTexture(true);
        node->setFiltering(QSGTexture::Linear);
        m_dirty = true;
    }
    const qreal scale = window()->effectiveDevicePixelRatio() * m_supersample;
    if (m_dirty || scale != m_renderedScale) {
        // Premultiplied upload without unpremultiply: light added to RGB with
        // untouched alpha survives to the compositor blend, as in the helper.
        auto *texture = window()->createTextureFromImage(renderImage(scale), QQuickWindow::TextureHasAlphaChannel);
        const auto mipmaps = m_supersample > 1 ? QSGTexture::Linear : QSGTexture::None;
        texture->setMipmapFiltering(mipmaps);
        node->setTexture(texture);
        // The material's setting overrides the texture's at bind time.
        for (auto *material : {node->material(), node->opaqueMaterial()})
            static_cast<QSGOpaqueTextureMaterial *>(material)->setMipmapFiltering(mipmaps);
        m_renderedScale = scale;
        m_dirty = false;
    }
    node->setRect(boundingRect());
    return node;
}
