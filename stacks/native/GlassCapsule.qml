import QtQuick

// glassblob.frag on one or two capsules, each uniform a property with a
// neutral default (no light, no ring, plain p-norm corners). Part of the
// native module so the stacks shell and Settings, separate Quickshell shells,
// share the shader's one list of uniforms: surfaces/GlassBlob.qml sets the
// tooltip's glass on it for the Grid header pill, Settings' search field its
// own. Capsule rectangles are in this item's coordinates; give them
// whole-pixel sizes, as the painter's 1x light map assumes. The item itself
// only needs to cover them.
ShaderEffect {
    readonly property size itemSize: Qt.size(width, height)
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

    // The caps' p-norm exponent (2: a circle).
    property real cornerExponent: 2
    // Continuous caps (glassblob.frag capsuleDistance): a corner reaching
    // capReach radii along the long side, its exponent easing from
    // cornerExponent at the end to capJunctionExponent there. The defaults
    // draw plain p-norm corners.
    property real capReach: 1
    property real capJunctionExponent: cornerExponent
    // The fill's edge, this far inside the outline.
    property real inset: 0
    property real innerEdge: Math.max(outerWidth * 1.5, 0.5)
    // A capsule's requested radius, which the painter's fades are sized from
    // (clamped to 32 like TooltipSurface).
    property real bodyRadius: Math.min(32, first.height / 2)
    property color fillColor: "transparent"
    property real deepDepth: 0
    property real deepLight: 0
    property real rimDepth: 0
    property real rimLight: 0
    property real outerWidth: 1
    property real outerOpacity: 0
    property real outerCenterStrength: 1
    property real outerCornerReach: 0.3
    // 1: the painter's Dual style (outerColor and innerColor rings) instead of
    // glass.
    property real dual: 0
    property color outerColor: "transparent"
    property color innerColor: "transparent"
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
    // The bell over a capsule's straight span only (the glass-light skill,
    // after MusiK's card): bellEnds where the caps begin, bellPeak mid-span,
    // on the glow and the top and bottom rim; the side rim at sideBell. 0:
    // the painter's bell across the whole capsule (the Grid pill's).
    property real bellSpan: 0
    property real bellPeak: 1
    property real sideBell: 0.70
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
    // How the two glows join: 0, the brighter (the Grid pill's); above 0, the
    // p-norm of that exponent, without the kink where a spreading ripple
    // crosses a held hover glow, and exact where either is alone
    // (glassblob.frag).
    property real glowBlend: 0
    fragmentShader: "qrc:/surfboard/stacks/glassblob.frag.qsb"
}
