import QtQuick

// A colour chip with the page's two rings: a white inner stroke and a dark
// half-pixel edge (inset 0 0 0 1px rgba(255,255,255,.2), 0 0 0 .5px dark).
Item {
    id: swatch

    property color color
    property real radius: 3
    property color innerRing: Qt.rgba(1, 1, 1, 0.2)
    property color outerRing: Qt.rgba(0, 0, 0, 0.65)

    Rectangle {
        x: -0.5
        y: -0.5
        width: swatch.width + 1
        height: swatch.height + 1
        radius: swatch.radius + 0.5
        color: "transparent"
        border.width: 0.5
        border.color: swatch.outerRing
    }
    Box {
        anchors.fill: parent
        radius: swatch.radius
        color: swatch.color
        borderWidth: 1
        borderColor: swatch.innerRing
    }
}
