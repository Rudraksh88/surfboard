import QtQuick
import Quickshell

Item {
    id: root
    property string name: ""
    property string uri: ""
    property string preview: ""
    property string icon: "application-x-generic"
    property bool selected: false
    signal activated(string uri)
    signal focused()
    Rectangle {
        anchors.fill: parent
        anchors.margins: -4
        color: root.selected || pointer.containsMouse ? "#25ffffff" : "transparent"
        border.color: root.selected ? "#88ffffff" : "transparent"
        radius: 8
        antialiasing: true
    }
    Image {
        anchors.fill: parent
        source: root.preview || Quickshell.iconPath(root.icon, true)
        sourceSize: Qt.size(256, 256)
        asynchronous: true
        fillMode: Image.PreserveAspectFit
        smooth: true
        mipmap: true
    }
    MouseArea {
        id: pointer
        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.activated(root.uri)
        onEntered: root.focused()
    }
}
