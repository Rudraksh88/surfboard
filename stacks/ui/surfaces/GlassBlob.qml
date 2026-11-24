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
    property real cornerExponent: dual ? 2 : -1 / Math.log2(0.5 + 0.375 * TooltipStyle.cornerRatio)
    // Continuous caps (glassblob.frag capsuleDistance): a corner reaching
    // capReach radii along the long side, its exponent easing from
    // cornerExponent at the end to capJunctionExponent there. The defaults
    // draw plain p-norm corners.
    property real capReach: 1
    property real capJunctionExponent: cornerExponent
    readonly property color outerColor: TooltipStyle.outerOutlineColor
    readonly property color innerColor: TooltipStyle.withAlpha(TooltipStyle.innerOutlineColor, 0.2)
    // The fill's edge, this far inside the outline (GlassBlobTest's parity
    // check draws the outline itself, at 0).
    property real inset: TooltipStyle.inset
    readonly property real innerEdge: Math.max(outerWidth * 1.5, 0.5)
    // A capsule's requested radius, which the painter's fades are sized from
    // (clamped to 32 like TooltipSurface).
    property real bodyRadius: Math.min(32, first.height / 2)
    // The fill and the glass default to the tooltip's (the Grid's pill sets
    // its own, GridStyle).
    property color fillColor: TooltipStyle.fillColor
    property real outerOpacity: TooltipStyle.glassOuterOpacity
    property real deepDepth: Math.max(0, Math.min(64, TooltipStyle.glassDeepDepth))
    property real deepLight: TooltipStyle.glassDeepLight
    property real rimDepth: Math.max(0, Math.min(12, TooltipStyle.glassRimDepth))
    property real rimLight: TooltipStyle.glassRimLight
    property real outerWidth: Math.max(0.25, Math.min(3, TooltipStyle.glassOuterWidth))
    property real outerCenterStrength: TooltipStyle.glassOuterCenterStrength
    property real outerCornerReach: TooltipStyle.glassOuterCornerReach
    // Radians up a cap by which the ring fades to its centre strength, by
    // angle (glassblob.frag); 0: the painter's horizontal gradient.
    property real ringFadeAngle: 0
    // 1: draw only the fill's coverage, in white, as a mask for the blur
    // behind the glass (HeaderBackdrop.qml).
    property real coverageOnly: 0
    // 1: the Grid panel's bell light (light swelling to mid-capsule, a side
    // rim, a dithered exponential glow). Off: the tooltip's, as the pills.
    property real bellRim: 0
    // bellRim's shape, as the painter's (tooltippaint.h Paint): the bell's
    // share at a capsule's ends, the side rim's next to the corners and at
    // mid-height with the curve between them (1 linear), the glow's falloff
    // and the light's colour (alpha scales it). The defaults are the Grid
    // panel's: no side rim at mid-height, white.
    property real bellEnds: 0.70
    property real sideRim: 0.35
    property real sideRimMiddle: 0
    property real sideRimCurve: 1
    property real bellFalloff: 2.5
    property color lightColor: "white"
    // Merged (SplitMotion's pillMerge): the pair drawn as one pill from
    // first's end to second's, first showing only where it stands out more
    // than firstSlack px past it (SplitMotion's folderSlack). 0: two capsules.
    property real pillMerge: 0
    property real firstSlack: 0
    // How far the facing ends (first's right, second's left) are circles
    // (SplitMotion's facingCircle).
    property real facingCircle: 0
    // The first capsule's share of the per-capsule terms (bell, ring, fades;
    // SplitMotion's folderShare).
    property real firstShare: 1
    // A touch glow (TouchGlow.js, glassblob.frag): white light by default,
    // glowStrength of glowColor at glowCenter (item coordinates), a Gaussian
    // of radius glowRadius; on the whole glass, or only on first (glowCapsule
    // 1) or second (2). 0: none.
    property point glowCenter: Qt.point(0, 0)
    property real glowRadius: 20
    property real glowStrength: 0
    property color glowColor: Qt.rgba(1, 1, 1, 0.12)
    property real glowCapsule: 0
    // The hover's glow: the same light, its own place, radius, strength and
    // capsule; where both glows light the glass the brighter shows.
    property point hoverCenter: Qt.point(0, 0)
    property real hoverRadius: 20
    property real hoverStrength: 0
    property real hoverCapsule: 0
    fragmentShader: "qrc:/surfboard/stacks/glassblob.frag.qsb"
}
