import QtQuick

GlassSurface {
    id: root
    property string text: ""
    property real maximumWidth: 260
    property real paddingX: 15
    property real paddingY: 6
    property color textColor: "white"
    property real fontSize: 14
    implicitWidth: Math.min(maximumWidth, title.implicitWidth + paddingX * 2)
    implicitHeight: title.implicitHeight + paddingY * 2
    radius: 5
    highlightStrength: 0.08
    specularStrength: 0.24
    Text {
        id: title
        anchors.fill: parent
        anchors.leftMargin: root.paddingX
        anchors.rightMargin: root.paddingX
        text: root.text
        color: root.textColor
        font.pixelSize: root.fontSize
        font.weight: 550
        elide: Text.ElideMiddle
        verticalAlignment: Text.AlignVCenter
        horizontalAlignment: Text.AlignHCenter
    }
}
