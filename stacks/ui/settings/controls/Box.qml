import QtQuick

// A rounded box whose fill runs under its border, as CSS paints a background
// beneath a border or an inset ring. (A Rectangle's own border leaves the
// fill out from under it, which shows with translucent colours.)
Item {
    id: box

    property color color: "transparent"
    property real radius: 0
    property real borderWidth: 0
    property color borderColor: "transparent"

    Rectangle {
        anchors.fill: parent
        radius: box.radius
        color: box.color
    }
    Rectangle {
        anchors.fill: parent
        visible: box.borderWidth > 0
        radius: box.radius
        color: "transparent"
        border.width: box.borderWidth
        border.color: box.borderColor
    }
}
