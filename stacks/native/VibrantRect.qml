import QtQuick

// A rounded rectangle in MacWhiteLabel's subdued vibrancy: it adds light to
// whatever is behind it instead of painting over it (vibrant.frag). The quad
// is padded so the antialiased edge is not clipped. Part of the native module
// so the dock can use it too (Quickshell loads no QML from outside a shell's
// own directory): the Grid's selection square, the dock's dots and separator.
ShaderEffect {
    id: rect
    property real rectWidth: 100
    property real rectHeight: 100
    property real cornerRadius: 6
    property real lift: 0.14
    // The plus-darker look (the dock's dots over light backdrops): black at
    // darkAlpha, crossfaded in by darkness (lib/vibrancy.mjs plusDarkerAlpha).
    property real darkness: 0
    property real darkAlpha: 0
    readonly property size rectSize: Qt.size(rectWidth, rectHeight)
    property real padding: 1
    x: -padding
    y: -padding
    width: rectWidth + padding * 2
    height: rectHeight + padding * 2
    fragmentShader: "qrc:/surfboard/stacks/vibrant.frag.qsb"
}
