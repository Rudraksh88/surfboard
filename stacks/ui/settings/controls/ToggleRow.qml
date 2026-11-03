import QtQuick
import ".."

// A form row that is one big switch button (frontend ToggleRow.svelte): the
// kit's regular Toggle, 54 x 24 track, 30 x 18 capsule knob inset 3 px. The
// row is the Tab stop; Space or Return flips it, and the switch wears the ring.
FormRow {
    id: row

    property bool checked: current === true

    format: v => v ? "On" : "Off"
    opacity: enabled ? 1 : 0.45
    activeFocusOnTab: true
    Keys.onPressed: event => { if (KeyFocus.activation(event, row)) row.sendCommit(!row.checked); }

    // the whole row is the button; the changed dot sits above it
    MouseArea {
        id: press
        parent: row
        z: -1
        anchors.fill: parent
        onPressed: row.forceActiveFocus()
        onClicked: row.sendCommit(!row.checked)
    }

    Switch {
        checked: row.checked
        pressed: press.pressed
        focusRing: row.activeFocus
    }
}
