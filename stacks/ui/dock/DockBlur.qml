// CSS blur() as a layer effect (docs/qml-dock-parity.md section 11): a
// Gaussian of standard deviation `blur` logical px, across in this pass and
// down in its own layer effect (dockblur.frag). With `shadowAlpha` set it
// draws the blurred silhouette in black at that alpha instead (drop-shadow).
import QtQuick
// Loads the native library that carries the shader resources.
import Surfboard.Stacks.Native

ShaderEffect {
    id: across
    property var source
    property real blur: 0
    property real shadowAlpha: 0
    // The silhouette is tinted in the second pass only.
    readonly property real shadow: 0
    // The window's ratio; layers render at it.
    readonly property real dpr: Window.window ? Window.window.devicePixelRatio : 1
    readonly property real sigma: blur * dpr
    readonly property vector2d direction: Qt.vector2d(1 / Math.max(1, width * dpr), 0)
    fragmentShader: "qrc:/surfboard/stacks/dockblur.frag.qsb"
    layer.enabled: true
    layer.smooth: true
    layer.effect: ShaderEffect {
        property var source
        readonly property vector2d direction: Qt.vector2d(0, 1 / Math.max(1, across.height * across.dpr))
        readonly property real sigma: across.sigma
        readonly property real shadow: across.shadowAlpha
        fragmentShader: across.fragmentShader
    }
}
