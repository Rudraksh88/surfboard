import QtQuick
import Surfboard.Stacks.Native

// A popup panel in the dock plate's glass, pointing at its anchor with the dock
// tooltip's arrow: the same cairo painter and arrow equations as the tooltip
// helper, fed the plate's fill, radius and glass values. The plate's deep glow
// would show the helper's pointer cut-out as a darker column, so the panel's
// light continues into the pointer instead. Where the plate helper's rules
// differ from the tooltip's (Dual corners, the dark ring's side stop), the
// panel follows the plate's, so every Dock plate row applies to it.
TooltipSurface {
    continuousArrowLight: true
    plateRules: true
    // Rex-style (2026-11-09): bell light, side rim, dithered glow.
    bellRim: true
    radius: PlateStyle.radius
    cornerRatio: PlateStyle.cornerRatio
    arrowHeight: TooltipStyle.arrowHeight
    arrowHalfWidth: TooltipStyle.arrowHalfWidth
    arrowShoulder: TooltipStyle.arrowShoulder
    arrowTipRadius: TooltipStyle.arrowTipRadius
    inset: TooltipStyle.inset
    fillColor: PlateStyle.fillColor
    outlineStyle: PlateStyle.outlineStyle
    outerOutlineColor: PlateStyle.outerOutlineColor
    innerOutlineColor: PlateStyle.innerOutlineColor
    glassDeepDepth: PlateStyle.glassDeepDepth
    glassDeepLight: PlateStyle.glassDeepLight
    glassRimDepth: PlateStyle.glassRimDepth
    glassRimLight: PlateStyle.glassRimLight
    glassOuterWidth: PlateStyle.glassOuterWidth
    glassOuterOpacity: PlateStyle.glassOuterOpacity
    glassOuterPlusDarker: PlateStyle.glassOuterPlusDarker
    glassOuterCenterStrength: PlateStyle.glassOuterCenterStrength
    glassOuterCornerReach: PlateStyle.glassOuterCornerReach
}
