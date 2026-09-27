import QtQuick
// Loads the native library that carries the shader resources.
import Surfboard.Stacks.Native

// The blur behind the Grid header's glass pill, for the scroll edges to show
// under its silhouette (ScrollEdges.qml). Rows scrolled under the header blur
// progressively towards the panel's top; behind the pill they blur more and
// evenly, so it reads as a layer of its own. Over the pill's area (its
// silhouette's extent on the device grid) two textures: the content the header
// strip shows there, blurred by a Gaussian across its rows and then down its
// columns (backdropblur.frag, at half resolution: the blur is far wider than a
// texel), and the pill's silhouette (its GlassBlob in coverage mode). The
// edges' pass then only looks them up: blurring there costs more than these
// small passes. Neither updates while nothing is scrolled under the header.
Item {
    id: backdrop
    // The scrolling body: its layer's texture is the content.
    property Item source: null
    // The pill's glass item in the source's coordinates, its silhouette (a
    // GlassBlob in coverage mode, covering that item) and the silhouette's
    // extent in the item.
    property rect glass
    property Item silhouette: null
    property rect extent: Qt.rect(0, 0, glass.width, glass.height)
    property bool active: false
    // The header strip's height in the source, which fades the content under
    // it (ScrollEdges.qml).
    property real topHeight: 0
    // The pill's opacity: its backdrop fades with it.
    property real strength: 1
    readonly property real blur: GridStyle.pillBackdropBlur
    // The window's ratio, not the output's integer one (see GridView.dpr).
    readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
    // Sizes in whole logical px that are whole device px too (2 at 1.5).
    readonly property int unit: {
        for (let n = 1; n <= 8; n++)
            if (Math.abs(n * dpr - Math.round(n * dpr)) < 1e-6) return n;
        return 1;
    }
    function align(left, top, right, bottom) {
        const x = Math.floor(left * dpr) / dpr, y = Math.floor(top * dpr) / dpr;
        return Qt.rect(x, y, Math.ceil((right - x) / unit) * unit, Math.ceil((bottom - y) / unit) * unit);
    }
    // The textures' area in the source's coordinates.
    readonly property rect area: align(glass.x + extent.x, glass.y + extent.y,
                                       glass.x + extent.x + extent.width, glass.y + extent.y + extent.height)
    // The first pass's rows reach above and below it as far as the second's
    // Gaussian does.
    readonly property real reach: Math.ceil(blur * 2.5) + 1
    readonly property rect acrossArea: align(area.x, area.y - reach, area.x + area.width, area.y + area.height + reach)
    readonly property alias texture: blurred
    readonly property alias mask: shape

    // Half sizes: their layers render at half the device resolution.
    ShaderEffect {
        id: across
        visible: false
        width: backdrop.acrossArea.width / 2
        height: backdrop.acrossArea.height / 2
        property var source: backdrop.source
        readonly property rect area: backdrop.acrossArea
        readonly property size sourceSize: backdrop.source ? Qt.size(backdrop.source.width, backdrop.source.height)
                                                           : Qt.size(1, 1)
        // Layers render at the device pixel ratio.
        readonly property size sourceTexels: Qt.size(sourceSize.width * backdrop.dpr, sourceSize.height * backdrop.dpr)
        readonly property vector2d direction: Qt.vector2d(1, 0)
        readonly property real sigma: backdrop.blur
        readonly property real topHeight: backdrop.topHeight
        readonly property real topAlpha: GridStyle.headerEdgeAlpha
        readonly property real topFadeEnd: GridStyle.headerEdgeFadeEnd
        fragmentShader: "qrc:/surfboard/stacks/backdropblur.frag.qsb"
    }
    ShaderEffectSource {
        id: acrossTexture
        visible: false
        sourceItem: across
        hideSource: true
        live: backdrop.active
        smooth: true
    }
    ShaderEffect {
        id: down
        visible: false
        width: backdrop.area.width / 2
        height: backdrop.area.height / 2
        property var source: acrossTexture
        // In the first pass's area.
        readonly property rect area: Qt.rect(0, backdrop.area.y - backdrop.acrossArea.y,
                                             backdrop.area.width, backdrop.area.height)
        readonly property size sourceSize: Qt.size(backdrop.acrossArea.width, backdrop.acrossArea.height)
        readonly property size sourceTexels: Qt.size(across.width * backdrop.dpr, across.height * backdrop.dpr)
        readonly property vector2d direction: Qt.vector2d(0, 1)
        readonly property real sigma: backdrop.blur
        readonly property real topHeight: 0
        readonly property real topAlpha: 1
        readonly property real topFadeEnd: 1
        fragmentShader: across.fragmentShader
    }
    ShaderEffectSource {
        id: blurred
        visible: false
        sourceItem: down
        hideSource: true
        live: backdrop.active
        smooth: true
    }
    ShaderEffectSource {
        id: shape
        visible: false
        sourceItem: backdrop.silhouette
        sourceRect: Qt.rect(backdrop.area.x - backdrop.glass.x, backdrop.area.y - backdrop.glass.y,
                            backdrop.area.width, backdrop.area.height)
        hideSource: true
        live: backdrop.active
        smooth: true
    }
}
