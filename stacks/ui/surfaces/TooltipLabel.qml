import QtQuick

// The dock tooltip's label: its bubble plus the helper's typography and
// padding. Single line; the tooltip ellipsizes at the end, Fan filenames
// override `elide` to keep their extensions visible.
TooltipBubble {
    id: root
    property string text: ""
    property real maximumWidth: 260
    property real paddingX: TooltipStyle.paddingX
    property real paddingY: TooltipStyle.paddingY
    property int elide: Text.ElideRight
    property alias textItem: title

    implicitWidth: Math.min(maximumWidth, Math.ceil(title.implicitWidth) + paddingX * 2)
    implicitHeight: Math.ceil(title.implicitHeight) + paddingY * 2 + arrowHeight

    Text {
        id: title
        x: root.paddingX
        y: root.paddingY
        width: Math.max(0, root.width - root.paddingX * 2)
        height: Math.max(0, root.height - root.paddingY * 2 - root.arrowHeight)
        text: root.text
        color: TooltipStyle.textColor
        font.family: TooltipStyle.fontFamily
        font.pixelSize: TooltipStyle.fontPixelSize
        font.weight: TooltipStyle.fontWeight
        font.variableAxes: TooltipStyle.fontVariableAxes
        renderType: TooltipStyle.textRenderType
        elide: root.elide
        maximumLineCount: 1
        verticalAlignment: Text.AlignVCenter
        horizontalAlignment: Text.AlignHCenter
    }
}
