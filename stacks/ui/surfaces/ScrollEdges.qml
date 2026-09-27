import QtQuick
// Loads the native library that carries the shader resources.
import Surfboard.Stacks.Native

// The Grid's scroll edges, as the layer effect of its scrolling body
// (edgeblur.frag): content under the header blurs and fades progressively
// towards the panel's top, and a shallower strip does the same at the bottom
// edge while more content remains below. Two passes: across the rows here,
// down the columns (with the fade) in this pass's own layer effect, which
// also shows the header pill's backdrop under its silhouette
// (HeaderBackdrop.qml, `glassBackdrop`; none by default).
ShaderEffect {
    id: across
    property var source
    property real topHeight: 0
    property real bottomStrength: 0
    property HeaderBackdrop glassBackdrop: null
    readonly property vector2d direction: Qt.vector2d(1, 0)
    readonly property real itemWidth: width
    readonly property real itemHeight: height
    // The window's ratio, not the output's integer one (see GridView.dpr).
    readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
    // Layers render at the device pixel ratio.
    readonly property vector2d texel: Qt.vector2d(1 / Math.max(1, width * dpr), 1 / Math.max(1, height * dpr))
    readonly property real topBlur: GridStyle.headerEdgeBlur
    readonly property real topAlpha: GridStyle.headerEdgeAlpha
    readonly property real topFadeEnd: GridStyle.headerEdgeFadeEnd
    readonly property real bottomHeight: GridStyle.bottomEdgeHeight
    readonly property real bottomBlur: GridStyle.bottomEdgeBlur
    readonly property real bottomAlpha: GridStyle.bottomEdgeAlpha
    readonly property real fade: 0
    // The backdrop's textures are the next pass's: here the content stands
    // in (a live texture would re-render this pass whenever it updates), as
    // it does there without a backdrop.
    readonly property var backdropTexture: source
    readonly property var backdropMask: source
    readonly property rect backdropArea: glassBackdrop ? glassBackdrop.area : Qt.rect(0, 0, 1, 1)
    readonly property real backdropStrength: glassBackdrop && glassBackdrop.active ? glassBackdrop.strength : 0
    fragmentShader: "qrc:/surfboard/stacks/edgeblur.frag.qsb"
    layer.enabled: true
    layer.smooth: true
    layer.effect: ShaderEffect {
        property var source
        readonly property vector2d direction: Qt.vector2d(0, 1)
        readonly property real itemWidth: across.itemWidth
        readonly property real itemHeight: across.itemHeight
        readonly property vector2d texel: across.texel
        readonly property real dpr: across.dpr
        readonly property real topHeight: across.topHeight
        readonly property real topBlur: across.topBlur
        readonly property real topAlpha: across.topAlpha
        readonly property real topFadeEnd: across.topFadeEnd
        readonly property real bottomHeight: across.bottomHeight
        readonly property real bottomBlur: across.bottomBlur
        readonly property real bottomAlpha: across.bottomAlpha
        readonly property real bottomStrength: across.bottomStrength
        readonly property real fade: 1
        readonly property var backdropTexture: across.glassBackdrop ? across.glassBackdrop.texture : source
        readonly property var backdropMask: across.glassBackdrop ? across.glassBackdrop.mask : source
        readonly property rect backdropArea: across.backdropArea
        readonly property real backdropStrength: across.backdropStrength
        fragmentShader: across.fragmentShader
    }
}
