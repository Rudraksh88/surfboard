import QtQuick
// Loads the native library that carries the shader resources.
import Surfboard.Stacks.Native

// A rounded rectangle in MacWhiteLabel's subdued vibrancy: it adds light to
// whatever is behind it instead of painting over it (vibrant.frag). The quad
// is padded so the antialiased edge is not clipped.
ShaderEffect {
    id: rect
    property real rectWidth: 100
    property real rectHeight: 100
    property real cornerRadius: 6
    property real lift: 0.14
    readonly property size rectSize: Qt.size(rectWidth, rectHeight)
    property real padding: 1
    x: -padding
    y: -padding
    width: rectWidth + padding * 2
    height: rectHeight + padding * 2
    fragmentShader: "qrc:/surfboard/stacks/vibrant.frag.qsb"
}
