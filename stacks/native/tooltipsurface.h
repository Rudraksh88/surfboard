#pragma once
#include "tooltippaint.h"
#include <QColor>
#include <QImage>
#include <QQuickItem>
class QSGSimpleTextureNode;
#include <QtQml/qqmlregistration.h>
#include <algorithm>

// The dock tooltip's surface as a Qt Quick item: same cairo painter, same
// tuning vocabulary, rendered at the window's device pixel ratio. Arrow height
// zero produces the arrowless pill used by Fan labels. Property defaults are
// the helper's defaults; TooltipStyle.qml binds the user's live settings.
class TooltipSurface : public QQuickItem {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(qreal radius READ radius WRITE setRadius NOTIFY styleChanged)
    Q_PROPERTY(qreal cornerRatio READ cornerRatio WRITE setCornerRatio NOTIFY styleChanged)
    Q_PROPERTY(qreal arrowHeight READ arrowHeight WRITE setArrowHeight NOTIFY styleChanged)
    Q_PROPERTY(qreal arrowHalfWidth READ arrowHalfWidth WRITE setArrowHalfWidth NOTIFY styleChanged)
    Q_PROPERTY(qreal arrowShoulder READ arrowShoulder WRITE setArrowShoulder NOTIFY styleChanged)
    Q_PROPERTY(qreal arrowTipRadius READ arrowTipRadius WRITE setArrowTipRadius NOTIFY styleChanged)
    Q_PROPERTY(qreal inset READ inset WRITE setInset NOTIFY styleChanged)
    // Pointer centre in item coordinates; NaN (the default) centres it.
    Q_PROPERTY(qreal arrowX READ arrowX WRITE setArrowX NOTIFY styleChanged)
    Q_PROPERTY(QColor fillColor READ fillColor WRITE setFillColor NOTIFY styleChanged)
    Q_PROPERTY(QString outlineStyle READ outlineStyle WRITE setOutlineStyle NOTIFY styleChanged)
    Q_PROPERTY(QColor outerOutlineColor READ outerOutlineColor WRITE setOuterOutlineColor NOTIFY styleChanged)
    Q_PROPERTY(QColor innerOutlineColor READ innerOutlineColor WRITE setInnerOutlineColor NOTIFY styleChanged)
    Q_PROPERTY(qreal glassDeepDepth READ glassDeepDepth WRITE setGlassDeepDepth NOTIFY styleChanged)
    Q_PROPERTY(qreal glassDeepLight READ glassDeepLight WRITE setGlassDeepLight NOTIFY styleChanged)
    Q_PROPERTY(qreal glassRimDepth READ glassRimDepth WRITE setGlassRimDepth NOTIFY styleChanged)
    Q_PROPERTY(qreal glassRimLight READ glassRimLight WRITE setGlassRimLight NOTIFY styleChanged)
    Q_PROPERTY(qreal glassOuterWidth READ glassOuterWidth WRITE setGlassOuterWidth NOTIFY styleChanged)
    Q_PROPERTY(qreal glassOuterOpacity READ glassOuterOpacity WRITE setGlassOuterOpacity NOTIFY styleChanged)
    Q_PROPERTY(bool glassOuterPlusDarker READ glassOuterPlusDarker WRITE setGlassOuterPlusDarker NOTIFY styleChanged)
    Q_PROPERTY(qreal glassOuterCenterStrength READ glassOuterCenterStrength WRITE setGlassOuterCenterStrength NOTIFY styleChanged)
    Q_PROPERTY(qreal glassOuterCornerReach READ glassOuterCornerReach WRITE setGlassOuterCornerReach NOTIFY styleChanged)
    // Grid panel only: glow and rim continue into the pointer instead of the
    // helper's cut-out (tooltip::Paint::continuousArrowLight).
    Q_PROPERTY(bool continuousArrowLight READ continuousArrowLight WRITE setContinuousArrowLight NOTIFY styleChanged)
    // Paint by the dock plate's rules where they differ from the tooltip's
    // (tooltip::Paint::plateRules): the Grid panel wears the plate's glass.
    Q_PROPERTY(bool plateRules READ plateRules WRITE setPlateRules NOTIFY styleChanged)
    // Grid panel only for now: Rex-style bell light, side rim and a
    // dithered glow (tooltip::Paint::bellRim). Needs continuousArrowLight.
    Q_PROPERTY(bool bellRim READ bellRim WRITE setBellRim NOTIFY styleChanged)
    // Render at this multiple of the device pixel ratio with mipmaps, for
    // surfaces that are rotated or captured into a higher-resolution layer.
    Q_PROPERTY(qreal supersample READ supersample WRITE setSupersample NOTIFY styleChanged)
public:
    explicit TooltipSurface(QQuickItem *parent = nullptr);

    qreal radius() const { return m_shape.radius; }
    qreal cornerRatio() const { return m_shape.k; }
    qreal arrowHeight() const { return m_shape.arrowHeight; }
    qreal arrowHalfWidth() const { return m_shape.arrowHalf; }
    qreal arrowShoulder() const { return m_shape.shoulder; }
    qreal arrowTipRadius() const { return m_shape.tipRadius; }
    qreal inset() const { return m_shape.inset; }
    qreal arrowX() const { return m_arrowX; }
    QColor fillColor() const;
    QString outlineStyle() const;
    QColor outerOutlineColor() const;
    QColor innerOutlineColor() const;
    qreal glassDeepDepth() const { return m_paint.glass.deepDepth; }
    qreal glassDeepLight() const { return m_paint.glass.deepLight; }
    qreal glassRimDepth() const { return m_paint.glass.rimDepth; }
    qreal glassRimLight() const { return m_paint.glass.rimLight; }
    qreal glassOuterWidth() const { return m_paint.glass.outerWidth; }
    qreal glassOuterOpacity() const { return m_paint.glass.outerOpacity; }
    bool glassOuterPlusDarker() const { return m_paint.glass.outerPlusDarker; }
    qreal glassOuterCenterStrength() const { return m_paint.glass.outerCenterStrength; }
    qreal glassOuterCornerReach() const { return m_paint.glass.outerCornerReach; }
    qreal supersample() const { return m_supersample; }
    bool continuousArrowLight() const { return m_paint.continuousArrowLight; }
    bool plateRules() const { return m_paint.plateRules; }
    bool bellRim() const { return m_paint.bellRim; }

    void setRadius(qreal v) { assign(m_shape.radius, v); }
    void setCornerRatio(qreal v) { assign(m_shape.k, v); }
    void setArrowHeight(qreal v) { assign(m_shape.arrowHeight, v); }
    void setArrowHalfWidth(qreal v) { assign(m_shape.arrowHalf, v); }
    void setArrowShoulder(qreal v) { assign(m_shape.shoulder, v); }
    void setArrowTipRadius(qreal v) { assign(m_shape.tipRadius, v); }
    void setInset(qreal v) { assign(m_shape.inset, v); }
    void setArrowX(qreal v);
    void setFillColor(const QColor &color);
    void setOutlineStyle(const QString &style);
    void setOuterOutlineColor(const QColor &color);
    void setInnerOutlineColor(const QColor &color);
    void setGlassDeepDepth(qreal v) { assign(m_paint.glass.deepDepth, v); }
    void setGlassDeepLight(qreal v) { assign(m_paint.glass.deepLight, v); }
    void setGlassRimDepth(qreal v) { assign(m_paint.glass.rimDepth, v); }
    void setGlassRimLight(qreal v) { assign(m_paint.glass.rimLight, v); }
    void setGlassOuterWidth(qreal v) { assign(m_paint.glass.outerWidth, v); }
    void setGlassOuterOpacity(qreal v) { assign(m_paint.glass.outerOpacity, v); }
    void setGlassOuterPlusDarker(bool v) { assign(m_paint.glass.outerPlusDarker, v); }
    void setGlassOuterCenterStrength(qreal v) { assign(m_paint.glass.outerCenterStrength, v); }
    void setGlassOuterCornerReach(qreal v) { assign(m_paint.glass.outerCornerReach, v); }
    void setContinuousArrowLight(bool v) { assign(m_paint.continuousArrowLight, v); }
    void setPlateRules(bool v) { assign(m_paint.plateRules, v); }
    void setBellRim(bool v) { assign(m_paint.bellRim, v); }
    void setSupersample(qreal v) { assign(m_supersample, std::clamp<qreal>(v, 1.0, 4.0)); }

    // Exposed for tests: the exact image the scene graph receives.
    QImage renderImage(qreal scale) const;

signals:
    void styleChanged();

protected:
    QSGNode *updatePaintNode(QSGNode *node, UpdatePaintNodeData *) override;
    void geometryChange(const QRectF &newGeometry, const QRectF &oldGeometry) override;
    void itemChange(ItemChange change, const ItemChangeData &value) override;

private:
    template <typename T> void assign(T &member, const T &value) {
        if (member == value) return;
        member = value;
        invalidate();
    }
    void invalidate();
    bool splitsPointer() const;
    qreal pointerBandHeight() const;
    void upload(QSGSimpleTextureNode *node, const QImage &image) const;
    tooltip::Shape m_shape;
    tooltip::Paint m_paint;
    qreal m_arrowX = qQNaN();
    qreal m_supersample = 1;
    qreal m_renderedScale = 0;
    bool m_dirty = true;
    bool m_bandDirty = true;
};
