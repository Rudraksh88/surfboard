import QtQuick
import ".."

// A System Settings group: a small header with the group's reset (or a
// note, or the group's own actions), the rounded list card holding the rows
// (the default children), a footnote, and an optional trailer under it.
Column {
    id: group

    property string title
    property string footnote
    property bool resettable: false
    property string resetTip
    // a note in place of the reset (Per-app Recent Files' rule count)
    property string note
    // groups that only show state have no reset at all
    property bool hasReset: true
    // beside the title, one shade back (Saved presets' count)
    property string count
    // the header's own buttons, 4 px apart, in place of the reset
    property alias actions: actionRow.data
    // Text.RichText for a footnote with an inline run in another face
    property int footnoteFormat: Text.PlainText
    // after the footnote (Presets' notice line), shown while trailerShown
    property alias trailer: trailerItem.data
    property bool trailerShown: false
    default property alias rows: card.data
    // the rows' column, for the search's jump (lib/search-target.mjs)
    readonly property alias card: card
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
            id: titleText
            x: 3
            anchors.verticalCenter: parent.verticalCenter
            text: group.title
            color: Style.ink
            font.weight: Font.DemiBold
            font.letterSpacing: 0.065
        }
        UiText {
            visible: group.count !== ""
            x: titleText.x + Math.ceil(titleText.implicitWidth * 64) / 64 + 10
            anchors.verticalCenter: parent.verticalCenter
            text: group.count
            color: Style.inkLo
            font.weight: Font.DemiBold
            elide: Text.ElideNone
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
        Row {
            id: actionRow
            x: parent.width - 3 - width
            height: parent.height
            spacing: 4
        }
        GhostButton {
            visible: group.note === "" && group.hasReset && actionRow.children.length === 0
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
        id: footnoteText
        visible: group.footnote !== ""
        x: 3
        width: group.width - 6
        textFormat: group.footnoteFormat
        // rich text takes its fixed line height from CSS, not lineHeight
        text: textFormat === Text.RichText
            ? "<div style=\"line-height:" + box + "px\">" + group.footnote + "</div>"
            : group.footnote
        color: Style.inkLo
        font.pixelSize: 11
        wrapMode: Text.WordWrap
        elide: Text.ElideNone
        lineBox: 11 * 1.45
    }

    Item {
        id: trailerItem
        visible: group.trailerShown
        width: group.width
        height: childrenRect.y + childrenRect.height
    }
}
