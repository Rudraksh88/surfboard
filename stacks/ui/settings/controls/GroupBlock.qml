import QtQuick
import ".."

// A System Settings group: a small header with the group's reset (or a
// note), the rounded list card holding the rows (the default children), and a
// footnote.
Column {
    id: group

    property string title
    property string footnote
    property bool resettable: false
    property string resetTip
    // a note in place of the reset (Per-app Recent Files' rule count)
    property string note
    default property alias rows: card.data
    signal reset()

    // Cancel only this group's rows, including rows nested in PlateRows.
    // A channel reset clears queued previews but cannot stop a row's timer.
    function cancelEdits(item) {
        if (typeof item.cancelEdit === "function") {
            item.cancelEdit();
            return;
        }
        for (const child of item.children || []) cancelEdits(child);
    }
    onReset: cancelEdits(card)

    spacing: 7

    Item {
        width: group.width
        height: 28
        UiText {
            x: 3
            anchors.verticalCenter: parent.verticalCenter
            text: group.title
            color: Style.ink
            font.weight: Font.DemiBold
            font.letterSpacing: 0.065
        }
        UiText {
            visible: group.note !== ""
            x: parent.width - 3 - width
            anchors.verticalCenter: parent.verticalCenter
            text: group.note
            color: Style.inkLo
            font.pixelSize: 11
            font.weight: Style.labelWeight
            elide: Text.ElideNone
        }
        GhostButton {
            visible: group.note === ""
            x: parent.width - 3 - width
            anchors.verticalCenter: parent.verticalCenter
            enabled: group.resettable
            tip: group.resetTip
            onClicked: group.reset()
        }
    }

    Item {
        width: group.width
        height: card.height + 2
        BoxShadow {
            box: Qt.rect(0, 0, group.width, card.height + 2)
            radius: 12
            offsetY: 1
            blur: 3
            color: Qt.rgba(0, 0, 0, 0.1)
        }
        Box {
            anchors.fill: parent
            radius: 12
            color: Qt.rgba(1, 1, 1, 0.045)
            borderWidth: 1
            borderColor: Qt.rgba(1, 1, 1, 0.055)
        }
        Column {
            id: card
            x: 1
            y: 1
            width: group.width - 2
        }
    }

    UiText {
        visible: group.footnote !== ""
        x: 3
        width: group.width - 6
        text: group.footnote
        color: Style.inkLo
        font.pixelSize: 11
        wrapMode: Text.WordWrap
        elide: Text.ElideNone
        lineBox: 11 * 1.45
    }
}
