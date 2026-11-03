import QtQuick
import ".."

// The page's text field (FilesSection.svelte .text-field): 24 px, the field
// fill with an inset shadow, an optional magnifier, a placeholder. Focused, its
// border turns accent and a 3 px soft ring appears (`:focus-within`, which a
// click shows too), both over 120 ms. Enter is `accepted`. A Tab stop (Tab
// selects the text); Escape clears the text, or with none goes on to close
// the window; Up/Down go to the text's start and end, as macOS fields do.
Item {
    id: field

    property alias text: input.text
    property string placeholder
    property bool search: false
    property alias maximumLength: input.maximumLength
    readonly property alias input: input
    signal accepted()

    implicitHeight: 24

    Rectangle {
        x: -3
        y: -3
        width: field.width + 6
        height: field.height + 6
        radius: Style.controlRadius + 3
        color: "transparent"
        border.width: 3
        border.color: Style.accentSoft
        opacity: input.activeFocus ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
    }
    Box {
        anchors.fill: parent
        radius: Style.controlRadius
        color: Style.fieldBg
        borderWidth: 1
        borderColor: input.activeFocus ? Style.accentLine : Qt.rgba(1, 1, 1, 0.08)
        Behavior on borderColor { ColorAnimation { duration: 120; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
    }
    // inset shadows sit inside the border (the padding box)
    BoxShadow {
        box: Qt.rect(1, 1, field.width - 2, field.height - 2)
        radius: Style.controlRadius - 1
        insetShadow: true
        offsetY: 1
        blur: 1.5
        color: Qt.rgba(0, 0, 0, 0.18)
    }

    Icon {
        visible: field.search
        x: 1 + 8
        y: (field.height - height) / 2
        folder: "glyphs"
        name: "search"
        size: 12
        opacity: 0.28
    }

    Text {
        visible: input.text === ""
        x: input.x
        width: input.width
        height: field.height
        verticalAlignment: Text.AlignVCenter
        text: field.placeholder
        color: Style.inkLo
        renderType: Text.QtRendering
        font: input.font
        clip: true
    }
    TextInput {
        id: input
        x: 1 + 8 + (field.search ? 12 + 6 : 0)
        width: field.width - x - 1 - 8
        height: field.height
        verticalAlignment: TextInput.AlignVCenter
        color: Style.inkHi
        selectionColor: Style.accent
        selectedTextColor: "white"
        renderType: Text.QtRendering
        font.hintingPreference: Font.PreferNoHinting
        font.family: Style.fontUi
        font.pixelSize: 12
        clip: true
        activeFocusOnTab: true
        Keys.onReturnPressed: field.accepted()
        Keys.onEnterPressed: field.accepted()
        Keys.onEscapePressed: event => {
            if (text !== "") text = "";
            else event.accepted = false;
        }
        Keys.onUpPressed: cursorPosition = 0
        Keys.onDownPressed: cursorPosition = length
    }
}
