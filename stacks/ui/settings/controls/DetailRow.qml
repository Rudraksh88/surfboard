import QtQuick
import ".."

// A status row (DetailRow.svelte, the kit's "Right Accessory: Label" row):
// an optional status light (ok, wait, error), the label and hint, and the
// detail text on the right. The detail keeps its width and the label takes
// what is left (the page's flex: 1 against flex: 0 1 auto).
Item {
    id: row

    property string label
    property string hint
    property string detail
    property string status

    readonly property bool first: !parent || parent.visibleChildren[0] === row
    readonly property real rule: first ? 0 : 1
    readonly property real contentTop: rule + Style.rowPadY
    readonly property real contentHeight: height - contentTop - Style.rowPadY
    readonly property real textNudge: Style.rowTextNudge(Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio)
    function place(itemHeight) {
        return contentTop + (contentHeight - itemHeight) / 2;
    }

    readonly property var lights: ({
        ok: ["#35c759", Qt.rgba(53 / 255, 199 / 255, 89 / 255, 0.5)],
        wait: ["#fac800", Qt.rgba(250 / 255, 200 / 255, 0, 0.4)],
        error: ["#ff5c60", Qt.rgba(1, 92 / 255, 96 / 255, 0.5)],
    })
    readonly property var light: lights[status] || null

    width: parent ? parent.width : 0
    implicitHeight: Math.max(Style.rowMinHeight,
                             contentTop + Math.max(copy.height, detailText.height) + Style.rowPadY)

    Rectangle {
        visible: !row.first
        width: row.width
        height: 1
        color: Style.hairline
    }

    Item {
        id: lamp
        visible: row.light !== null
        x: Style.rowPadX
        y: row.place(7)
        width: 7
        height: 7
        // box-shadow: 0 0 6px
        BoxShadow {
            box: Qt.rect(0, 0, 7, 7)
            radius: 3.5
            blur: 6
            color: row.light ? row.light[1] : "transparent"
        }
        Rectangle {
            anchors.fill: parent
            radius: 3.5
            color: row.light ? row.light[0] : "transparent"
        }
    }

    Item {
        id: copy
        x: Style.rowPadX + (lamp.visible ? 7 + 10 : 0)
        y: row.place(height) + row.textNudge
        width: Math.max(0, detailText.x - 10 - x)
        height: row.hint ? Style.labelLine + 2 + Style.hintLine : Style.labelLine

        UiText {
            width: copy.width
            lineBox: Style.labelLine
            text: row.label
            font.weight: Style.labelWeight
        }
        UiText {
            visible: row.hint !== ""
            y: Style.labelLine + 2
            width: copy.width
            lineBox: Style.hintLine
            text: row.hint
            color: Style.ink
            font.pixelSize: Style.hintSize
        }
    }

    // its `normal` 15 px line box already centres the glyphs: no nudge
    UiText {
        id: detailText
        readonly property real room: row.width - 2 * Style.rowPadX - (lamp.visible ? 7 + 10 : 0) - 10
        width: Math.min(Math.ceil(implicitWidth * 64) / 64, Math.max(0, room))
        x: row.width - Style.rowPadX - width
        y: row.place(height)
        horizontalAlignment: Text.AlignRight
        text: row.detail
        color: Style.ink
        font.weight: Style.labelWeight
    }
}
