import QtQuick
import Quickshell

Item {
    id: root
    property string name: ""
    property string uri: ""
    property string preview: ""
    property string icon: "application-x-generic"
    property bool selected: false
    property bool interactive: true
    property bool hoverHighlight: true
    readonly property bool hovered: pointer.containsMouse
    signal activated(string uri)
    signal menuRequested(var anchor, string uri, point position)
    signal dragRequested(string uri, string icon, string preview)
    signal focused()
    Rectangle {
        anchors.fill: parent
        anchors.margins: -4
        color: root.selected || (root.hoverHighlight && pointer.containsMouse) ? "#25ffffff" : "transparent"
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
    FilePointer {
        id: pointer
        anchors.fill: parent
        enabled: root.interactive
        uri: root.uri
        icon: root.icon
        preview: root.preview
        onActivated: uri => root.activated(uri)
        onMenuRequested: (anchor, uri, position) => root.menuRequested(anchor, uri, position)
        onDragRequested: (uri, icon, preview) => root.dragRequested(uri, icon, preview)
        onEntered: root.focused()
    }
}
