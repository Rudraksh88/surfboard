import QtQuick
import QtQuick.Shapes
import "LabelShape.js" as LabelShape

// A Grid cell's text: the filename on up to two lines (the second
// middle-elided so the extension stays), then size and kind. Selected, the
// rows sit on one accent fill that follows the text with rounded shoulders
// (LabelShape.connectedPath, ported from the user's Dolphin fork).
Item {
    id: label
    property string name: ""
    // File size in bytes; negative for none (folders).
    property real bytes: -1
    // KDE's IEC units ("54.2 KiB"); Qt says "1 bytes", Dolphin "1 byte".
    readonly property string size: bytes < 0 ? ""
        : bytes === 1 ? qsTr("1 byte") : Qt.locale().formattedDataSize(bytes, 1, Locale.DataSizeIecFormat)
    property string kind: ""
    property bool selected: false
    // Hover shows the fill fainter, without selecting.
    property bool hovered: false
    property real maxTextWidth: width - 24
    readonly property real padY: GridStyle.labelPaddingY
    readonly property var nameLines: LabelShape.wrapName(name, maxTextWidth,
        text => GridStyle.nameMetrics.advanceWidth(text),
        (text, width) => GridStyle.nameMetrics.elidedText(text, Qt.ElideMiddle, width))
    // Each row's text box ({text, detail, width, top, height}), measured in
    // the font it is drawn with; size and kind rows are smaller.
    readonly property var rows: {
        const rows = nameLines.map(text => ({ text: text, detail: false }));
        if (size) rows.push({ text: size, detail: true });
        if (kind) rows.push({ text: kind, detail: true });
        let top = padY;
        for (const row of rows) {
            const metrics = row.detail ? GridStyle.detailMetrics : GridStyle.nameMetrics;
            row.width = Math.min(maxTextWidth, metrics.advanceWidth(row.text));
            row.height = row.detail ? GridStyle.detailRowHeight : GridStyle.rowHeight;
            row.top = top;
            top += row.height;
        }
        return rows;
    }
    readonly property var rowRects: LabelShape.rowRects(rows, width / 2, GridStyle.labelPaddingX, padY)
    readonly property string fillPath: LabelShape.connectedPath(rowRects, GridStyle.labelRadius)
    // Whether a point (in this item) is on the text rows, padded as the fill.
    function hits(x, y) {
        return rowRects.some(rect => x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom);
    }
    implicitHeight: rows.reduce((height, row) => height + row.height, padY * 2)

    Shape {
        anchors.fill: parent
        opacity: label.selected ? 1 : label.hovered ? GridStyle.hoverOpacity : 0
        visible: opacity > 0
        Behavior on opacity {
            NumberAnimation { duration: GridStyle.highlightFadeMs; easing.type: Easing.OutCubic }
        }
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: -1
            fillColor: GridStyle.selectionColor
            PathSvg { path: label.fillPath }
        }
    }
    Repeater {
        model: label.rows
        Text {
            required property var modelData
            y: modelData.top
            width: label.width
            height: modelData.height
            text: modelData.text
            color: label.selected ? GridStyle.selectedTextColor
                : modelData.detail ? GridStyle.detailColor : GridStyle.nameColor
            Behavior on color {
                ColorAnimation { duration: GridStyle.highlightFadeMs; easing.type: Easing.OutCubic }
            }
            font.family: GridStyle.fontFamily
            font.pixelSize: modelData.detail ? GridStyle.detailFontPixelSize : GridStyle.fontPixelSize
            font.weight: modelData.detail ? GridStyle.fontWeight : GridStyle.nameFontWeight
            font.variableAxes: modelData.detail ? GridStyle.fontVariableAxes : GridStyle.nameFontVariableAxes
            font.features: GridStyle.fontFeatures
            font.letterSpacing: GridStyle.letterSpacing
            renderType: Text.NativeRendering
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: modelData.detail ? Text.ElideRight : Text.ElideMiddle
            leftPadding: (label.width - label.maxTextWidth) / 2
            rightPadding: leftPadding
        }
    }
}
