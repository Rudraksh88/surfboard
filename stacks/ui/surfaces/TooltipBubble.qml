import QtQuick
import Surfboard.Stacks.Native

// A dock-tooltip surface bound to the shared TooltipStyle. Arrow height zero
// (the default) is the pill; pass the style's arrowHeight for a pointed body.
// Override any property locally when a surface must deviate.
TooltipSurface {
    id: bubble
    property bool hovered: false
    // HSL lightness added to the fill while hovered; the dock tooltip itself
    // has no hover state. Alpha stays the tooltip's.
    property real hoverLift: 0.16
    readonly property color baseFillColor: TooltipStyle.fillColor

    radius: TooltipStyle.radius
    cornerRatio: TooltipStyle.cornerRatio
    arrowHeight: 0
    arrowHalfWidth: TooltipStyle.arrowHalfWidth
    arrowShoulder: TooltipStyle.arrowShoulder
    arrowTipRadius: TooltipStyle.arrowTipRadius
    inset: TooltipStyle.inset
    fillColor: hovered
        ? Qt.hsla(baseFillColor.hslHue, baseFillColor.hslSaturation,
            Math.min(1, baseFillColor.hslLightness + hoverLift), baseFillColor.a)
        : baseFillColor
    property int hoverFadeMs: 160
    Behavior on fillColor { ColorAnimation { duration: bubble.hoverFadeMs; easing.type: Easing.OutQuad } }
    outlineStyle: TooltipStyle.outlineStyle
    outerOutlineColor: TooltipStyle.outerOutlineColor
    innerOutlineColor: TooltipStyle.innerOutlineColor
    glassDeepDepth: TooltipStyle.glassDeepDepth
    glassDeepLight: TooltipStyle.glassDeepLight
    glassRimDepth: TooltipStyle.glassRimDepth
    glassRimLight: TooltipStyle.glassRimLight
    glassOuterWidth: TooltipStyle.glassOuterWidth
    glassOuterOpacity: TooltipStyle.glassOuterOpacity
    glassOuterPlusDarker: TooltipStyle.glassOuterPlusDarker
    glassOuterCenterStrength: TooltipStyle.glassOuterCenterStrength
    glassOuterCornerReach: TooltipStyle.glassOuterCornerReach
}
