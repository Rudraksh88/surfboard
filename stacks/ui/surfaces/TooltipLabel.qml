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
    property int textRenderType: TooltipStyle.textRenderType
    // Overall raster multiple for the glyphs when supersampled (the nested
    // text layer runs at textSupersample / supersample of the 2x text).
    property real textSupersample: 3.2
    property alias textItem: title
    // Opaque black over light backdrops, as the dock tooltip's text
    // (BackdropTone, docs/adaptive-dots.md "Fan labels").
    property bool darkText: false
    // The 150 ms change of colour, as the dock tooltip's text; off, at once.
    property bool animateText: true
    readonly property color shownTextColor: darkText ? "black" : TooltipStyle.textColor

    // Sizes land on the device pixel grid so the surface texture maps 1:1.
    // The window's ratio, not the output's integer one (1.5, not 2, on a
    // 1.5-scale output).
    readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
    function toGrid(v) { return Math.ceil(v * dpr) / dpr; }
    // Measured at 1x regardless of supersampling so every row's pill is the
    // same height. The width also fits the text as drawn: hinted at 2x it can
    // be a hair wider than at 1x, which elided short names on tilted rows.
    implicitWidth: toGrid(Math.min(maximumWidth,
        Math.max(probe.implicitWidth, title.implicitWidth / supersample) + paddingX * 2))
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
    // The text also gets its own layer at twice that again with a mipmap box
    // filter, so hinted glyph edges are pre-filtered before the enclosing
    // layer's bilinear resample under rotation; the bubble itself stays on the
    // sharper bilinear path.
    Text {
        id: title
        x: root.paddingX
        y: root.paddingY
        transformOrigin: Item.TopLeft
        scale: 1 / root.supersample
        layer.enabled: root.supersample > 1
        layer.smooth: true
        layer.mipmap: true
        layer.textureSize: Qt.size(Math.ceil(width * root.dpr * root.textSupersample / root.supersample),
            Math.ceil(height * root.dpr * root.textSupersample / root.supersample))
        width: Math.max(0, root.width - root.paddingX * 2) * root.supersample
        height: Math.max(0, root.height - root.paddingY * 2 - root.arrowHeight) * root.supersample
        text: root.text
        color: root.shownTextColor
        Behavior on color { enabled: root.animateText; ColorAnimation { duration: 150 } }
        font.family: TooltipStyle.fontFamily
        font.pixelSize: TooltipStyle.fontPixelSize * root.supersample
        font.weight: TooltipStyle.fontWeight
        font.variableAxes: TooltipStyle.fontVariableAxes
        renderType: root.textRenderType
        elide: root.elide
        maximumLineCount: 1
        verticalAlignment: Text.AlignVCenter
        horizontalAlignment: Text.AlignHCenter
    }
}
