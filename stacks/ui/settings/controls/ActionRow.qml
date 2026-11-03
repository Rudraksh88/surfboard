import QtQuick
import ".."

// The 48 px row of Presets and Updates (.baseline-row, .preset-row,
// .update-row): a name and a line under it, then the row's controls (the
// default children) 10 px apart on the right, padding 7/12/7/14. A preset row
// adds a leading 18 px mark column and its active tint, which fills the row's
// border box under the hairline, rounded where the row starts or ends the
// card. The page's grid keeps the gap before the controls' column even when
// it is empty ("This build").
Item {
    id: row

    property string label
    property string hint
    // the hint is the update command, in the mono face
    property bool hintMono: false
    property real leadWidth: 0
    property color tint: "transparent"
    default property alias controls: trailing.data
    property alias lead: leading.data

    readonly property bool first: !parent || parent.visibleChildren[0] === row
    readonly property bool last: !parent
        || parent.visibleChildren[parent.visibleChildren.length - 1] === row
    readonly property real rule: first ? 0 : 1
    readonly property real contentTop: rule + 7
    readonly property real contentHeight: height - contentTop - 7
    readonly property real textNudge: Style.rowTextNudge(Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio)
    function place(itemHeight) {
        return contentTop + (contentHeight - itemHeight) / 2;
    }

    width: parent ? parent.width : 0
    implicitHeight: Math.max(48, contentTop + Math.max(copy.height, trailing.height) + 7)

    Rectangle {
        anchors.fill: parent
        visible: row.tint.a > 0
        topLeftRadius: row.first ? 11 : 0
        topRightRadius: row.first ? 11 : 0
        bottomLeftRadius: row.last ? 11 : 0
        bottomRightRadius: row.last ? 11 : 0
        color: row.tint
    }
    Rectangle {
        visible: !row.first
        width: row.width
        height: 1
        color: Style.hairline
    }

    Item {
        id: leading
        visible: row.leadWidth > 0
        x: 14
        y: row.place(height)
        width: row.leadWidth
        // the 16 px mark box
        height: 16
    }

    Item {
        id: copy
        x: 14 + (row.leadWidth > 0 ? row.leadWidth + 10 : 0)
        y: row.place(height) + row.textNudge
        width: Math.max(0, trailing.x - 10 - x)
        height: Style.labelLine + 2 + Style.hintLine

        UiText {
            width: copy.width
            lineBox: Style.labelLine
            text: row.label
            font.weight: Style.labelWeight
        }
        UiText {
            y: Style.labelLine + 2
            width: copy.width
            lineBox: Style.hintLine
            text: row.hint
            color: Style.ink
            font.family: row.hintMono ? Style.fontMono : Style.fontUi
            font.pixelSize: row.hintMono ? 10 : Style.hintSize
        }
    }

    Row {
        id: trailing
        x: row.width - 12 - width
        y: row.place(height)
        spacing: 10
    }
}
