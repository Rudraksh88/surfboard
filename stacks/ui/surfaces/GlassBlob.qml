import QtQuick
// Loads the native library that carries the shader resources.
import Surfboard.Stacks.Native

// The dock tooltip's surface (Glass or Dual) on one or two capsules
// (glassblob.frag), for surfaces that change shape: the Grid header's action
// pill and its gooey split into a folder button and a search field. At rest a capsule matches a TooltipSurface
// pill of the same size (GlassBlobTest.qml). Capsule rectangles are in
// this item's coordinates; give them whole-pixel sizes, as the painter's 1x
// light map assumes. The item itself only needs to cover them.
ShaderEffect {
    id: blob
    property rect first: Qt.rect(0, 0, width, height)
    // Zero width: a single capsule.
    property rect second: Qt.rect(0, 0, 0, 0)
    // The capsules combine as a plain union with a liquid bridge on the line
    // y = neckY between their facing caps (SplitMotion.js): (cap centre x1,
    // cap centre x2, fillet circle centre x, its height above the line) and
    // the fillet radius (zero: no bridge). `melt` fades the outline into a
    // field blend of the capsules: a smooth union of radius meltRadius.
    property vector4d bridge: Qt.vector4d(0, 0, 0, 0)
    property real bridgeRadius: 0
    property real melt: 0
    property real meltRadius: 0
    property real neckY: height / 2

    readonly property size itemSize: Qt.size(width, height)
    // The painter's cubic corner handle k as a p-norm exponent with the same
    // 45-degree extent: sqrt(2) 2^(-1/n) = 0.7071 + 0.5303 k (n = 2 is a circle).
    // Dual keeps circular corners, as the painter does.
    readonly property real dual: TooltipStyle.outlineStyle === "glass" ? 0 : 1
    readonly property real cornerExponent: dual ? 2 : -1 / Math.log2(0.5 + 0.375 * TooltipStyle.cornerRatio)
    readonly property color outerColor: TooltipStyle.outerOutlineColor
    readonly property color innerColor: TooltipStyle.withAlpha(TooltipStyle.innerOutlineColor, 0.2)
    readonly property real inset: TooltipStyle.inset
    readonly property real innerEdge: Math.max(outerWidth * 1.5, 0.5)
    // A capsule's requested radius, which the painter's fades are sized from
    // (clamped to 32 like TooltipSurface).
    property real bodyRadius: Math.min(32, first.height / 2)
    // The fill and the glass's dark ring strength default to the tooltip's
    // (the Grid's pill sets its own, GridStyle).
    property color fillColor: TooltipStyle.fillColor
    property real outerOpacity: TooltipStyle.glassOuterOpacity
    readonly property real deepDepth: Math.max(0, Math.min(64, TooltipStyle.glassDeepDepth))
    readonly property real deepLight: TooltipStyle.glassDeepLight
    readonly property real rimDepth: Math.max(0, Math.min(12, TooltipStyle.glassRimDepth))
    readonly property real rimLight: TooltipStyle.glassRimLight
    readonly property real outerWidth: Math.max(0.25, Math.min(3, TooltipStyle.glassOuterWidth))
    readonly property real outerCenterStrength: TooltipStyle.glassOuterCenterStrength
    readonly property real outerCornerReach: TooltipStyle.glassOuterCornerReach
    // 1: draw only the fill's coverage, in white, as a mask for the blur
    // behind the glass (HeaderBackdrop.qml).
    property real coverageOnly: 0
    // 1: the Grid panel's bell light (light swelling to mid-capsule, a side
    // rim, a dithered exponential glow). Off: the tooltip's, as the pills.
    property real bellRim: 0
    fragmentShader: "qrc:/surfboard/stacks/glassblob.frag.qsb"
}
