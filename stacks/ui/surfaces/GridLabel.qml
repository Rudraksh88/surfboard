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
    property real maxTextWidth: width - 24
    readonly property real rowHeight: GridStyle.rowHeight
    readonly property real padY: GridStyle.labelPaddingY
    readonly property var nameLines: LabelShape.wrapName(name, maxTextWidth,
        text => metrics.advanceWidth(text),
        (text, width) => metrics.elidedText(text, Qt.ElideMiddle, width))
    readonly property var rows: {
        const rows = nameLines.map(text => ({ text: text, detail: false }));
        if (size) rows.push({ text: size, detail: true });
        if (kind) rows.push({ text: kind, detail: true });
        return rows;
    }
    readonly property string fillPath: LabelShape.connectedPath(LabelShape.rowRects(
        rows.map((row, index) => ({
            width: Math.min(maxTextWidth, metrics.advanceWidth(row.text)),
            top: padY + index * rowHeight,
            height: rowHeight
        })), width / 2, GridStyle.labelPaddingX, padY), GridStyle.labelRadius)
    implicitHeight: rows.length * rowHeight + padY * 2

    FontMetrics {
        id: metrics
        font.family: GridStyle.fontFamily
        font.pixelSize: GridStyle.fontPixelSize
        font.weight: GridStyle.fontWeight
        font.variableAxes: GridStyle.fontVariableAxes
        font.features: GridStyle.fontFeatures
    }
    Shape {
        anchors.fill: parent
        opacity: label.selected ? 1 : 0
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
            required property int index
            y: label.padY + index * label.rowHeight
            width: label.width
            height: label.rowHeight
            text: modelData.text
            color: label.selected ? GridStyle.selectedTextColor
                : modelData.detail ? GridStyle.detailColor : GridStyle.nameColor
            Behavior on color {
                ColorAnimation { duration: GridStyle.highlightFadeMs; easing.type: Easing.OutCubic }
            }
            font.family: GridStyle.fontFamily
            font.pixelSize: GridStyle.fontPixelSize
            font.weight: GridStyle.fontWeight
            font.variableAxes: GridStyle.fontVariableAxes
            font.features: GridStyle.fontFeatures
            renderType: Text.NativeRendering
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: modelData.detail ? Text.ElideRight : Text.ElideMiddle
            leftPadding: (label.width - label.maxTextWidth) / 2
            rightPadding: leftPadding
        }
    }
}
