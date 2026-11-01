import QtQuick

// A white SVG glyph from assets/ (Lucide icons, control glyphs) drawn at
// `size` logical px; `opacity` tints it as CSS colour alpha did.
Image {
    property string name
    property string folder: "icons"
    property real size: 16

    width: size
    height: size
    // centring anchors would round to whole logical px (1.5 device px)
    anchors.alignWhenCentered: false
    source: name ? Qt.resolvedUrl("../assets/" + folder + "/" + name + ".svg") : ""
    sourceSize: Qt.size(width, height)
    fillMode: Image.Stretch
    smooth: true
    cache: true
}
