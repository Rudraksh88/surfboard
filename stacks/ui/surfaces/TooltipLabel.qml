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

    // Sizes land on the device pixel grid so the surface texture maps 1:1.
    readonly property real dpr: Screen.devicePixelRatio
    function toGrid(v) { return Math.ceil(v * dpr) / dpr; }
    // Measured at 1x regardless of supersampling so every row's pill is the
    // same height.
    implicitWidth: toGrid(Math.min(maximumWidth, probe.implicitWidth + paddingX * 2))
    implicitHeight: toGrid(probe.implicitHeight + paddingY * 2 + arrowHeight)
    Text {
        id: probe
        visible: false
        text: root.text
        font.family: TooltipStyle.fontFamily
        font.pixelSize: TooltipStyle.fontPixelSize
        font.weight: TooltipStyle.fontWeight
        font.variableAxes: TooltipStyle.fontVariableAxes
        renderType: TooltipStyle.textRenderType
    }

    // With supersample > 1 the glyphs are rasterized at that multiple and the
    // item scaled back, so a 2x layer captures real 2x text, not upscaled 1x.
    Text {
        id: title
        x: root.paddingX
        y: root.paddingY
        transformOrigin: Item.TopLeft
        scale: 1 / root.supersample
        width: Math.max(0, root.width - root.paddingX * 2) * root.supersample
        height: Math.max(0, root.height - root.paddingY * 2 - root.arrowHeight) * root.supersample
        text: root.text
        color: TooltipStyle.textColor
        font.family: TooltipStyle.fontFamily
        font.pixelSize: TooltipStyle.fontPixelSize * root.supersample
        font.weight: TooltipStyle.fontWeight
        font.variableAxes: TooltipStyle.fontVariableAxes
        renderType: TooltipStyle.textRenderType
        elide: root.elide
        maximumLineCount: 1
        verticalAlignment: Text.AlignVCenter
        horizontalAlignment: Text.AlignHCenter
    }
}
