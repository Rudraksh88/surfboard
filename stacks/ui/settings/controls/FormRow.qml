import QtQuick
import ".."

// One macOS form row (kit: 42 px minimum, 10/16 padding, 16 px gap): the
// label with its changed dot and the hint on the left, the row's control
// (the default children) on the right. Every row but a group's first carries
// the hairline above it.
//
// A row edits `source[key]` against `base[key]` (the baseline) and sends
// through its section's patch `channel` under `path`: preview(...path, key,
// value) while it moves, commit(...path, key, value) when it settles. The
// changed dot restores the baseline through the same commit.
Item {
    id: row

    property string label
    property string hint
    property var source
    property var base
    property string key
    property var channel: null
    property var path: []
    property var current: source ? source[key] : undefined
    property var baseValue: base ? base[key] : undefined
    property bool changed: baseValue !== undefined && current !== baseValue
    property var format: value => String(value)
    // OutlineStyleRow: tall thumbnails, so the copy keeps the short rows' top
    property bool alignTop: false
    property real padBottom: Style.rowPadY
    default property alias control: trailing.data
    signal preview(var value)
    signal commit(var value)
    // A restore replaces an unfinished edit; controls drop their local timers
    // and text before the new canonical value arrives.
    signal cancelEdit()

    // Made and bound: a dot that appears from here on came from a change.
    property bool settled: false
    Component.onCompleted: settled = true

    function sendPreview(value) {
        preview(value);
        if (channel) channel.preview.apply(null, path.concat([key, value]));
    }
    function sendCommit(value) {
        commit(value);
        if (channel) channel.commit.apply(null, path.concat([key, value]));
    }

    // a container of rows that continues a group (PlateRows) says so
    readonly property bool first: !parent || (parent.visibleChildren[0] === row && !parent.continues)
    readonly property real rule: first ? 0 : 1
    readonly property real contentTop: rule + Style.rowPadY
    readonly property real contentHeight: height - contentTop - padBottom

    readonly property real textNudge: Style.rowTextNudge(Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio)
    function place(itemHeight) {
        return alignTop ? contentTop : contentTop + (contentHeight - itemHeight) / 2;
    }

    width: parent ? parent.width : 0
    implicitHeight: Math.max(Style.rowMinHeight,
                             contentTop + Math.max(copy.height, trailing.height) + padBottom)

    Rectangle {
        visible: !row.first
        width: row.width
        height: 1
        color: Style.hairline
    }

    Item {
        id: copy
        x: Style.rowPadX
        y: row.place(height) + row.textNudge
        width: trailing.x - Style.rowGap - x
        height: row.hint ? Style.labelLine + 2 + Style.hintLine : Style.labelLine

        UiText {
            id: labelText
            width: Math.min(implicitWidth, copy.width - (dot.active ? 6 + 7 : 0))
            lineBox: Style.labelLine
            text: row.label
            font.weight: Style.labelWeight
        }
        // made only while the row differs (and through its fade-out): most
        // rows never need its glow, tooltip and handlers
        Loader {
            id: dot
            x: labelText.width + 7
            y: (Style.labelLine - 6) / 2
            active: row.changed || fading.running
            sourceComponent: ChangedDot {
                fadeIn: row.settled
                changed: row.changed
                restorable: row.baseValue !== undefined
                from: row.baseValue
                to: row.current
                format: row.format
                onRestore: value => {
                    row.cancelEdit();
                    row.sendCommit(value);
                }
            }
        }
        Timer {
            id: fading
            interval: 200
        }
        Connections {
            target: row
            function onChangedChanged() { if (!row.changed) fading.restart(); }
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

    Item {
        id: trailing
        x: row.width - Style.rowPadX - width
        y: row.place(height)
        width: childrenRect.width
        height: childrenRect.height
    }
}
