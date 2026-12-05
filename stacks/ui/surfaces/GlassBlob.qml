import QtQuick
// Loads the native library that carries the shader resources.
import Surfboard.Stacks.Native

// The dock tooltip's surface (Glass or Dual) on one or two capsules
// (glassblob.frag), for surfaces that change shape: the Grid header's action
// pill and its gooey split into a folder button and a search field. At rest a capsule matches a TooltipSurface
// pill of the same size (GlassBlobTest.qml). The shader's uniforms are the
// native module's GlassCapsule (shared with Settings' search field); this
// gives them the tooltip's glass by default.
GlassCapsule {
    id: blob

    // The painter's cubic corner handle k as a p-norm exponent with the same
    // 45-degree extent: sqrt(2) 2^(-1/n) = 0.7071 + 0.5303 k (n = 2 is a circle).
    // Dual keeps circular corners, as the painter does.
    dual: TooltipStyle.outlineStyle === "glass" ? 0 : 1
    cornerExponent: dual ? 2 : -1 / Math.log2(0.5 + 0.375 * TooltipStyle.cornerRatio)
    outerColor: TooltipStyle.outerOutlineColor
    innerColor: TooltipStyle.withAlpha(TooltipStyle.innerOutlineColor, 0.2)
    // The fill's edge, this far inside the outline (GlassBlobTest's parity
    // check draws the outline itself, at 0).
    inset: TooltipStyle.inset
    // The fill and the glass default to the tooltip's (the Grid's pill sets
    // its own, GridStyle).
    fillColor: TooltipStyle.fillColor
    outerOpacity: TooltipStyle.glassOuterOpacity
    deepDepth: Math.max(0, Math.min(64, TooltipStyle.glassDeepDepth))
    deepLight: TooltipStyle.glassDeepLight
    rimDepth: Math.max(0, Math.min(12, TooltipStyle.glassRimDepth))
    rimLight: TooltipStyle.glassRimLight
    outerWidth: Math.max(0.25, Math.min(3, TooltipStyle.glassOuterWidth))
    outerCenterStrength: TooltipStyle.glassOuterCenterStrength
    outerCornerReach: TooltipStyle.glassOuterCornerReach
}
