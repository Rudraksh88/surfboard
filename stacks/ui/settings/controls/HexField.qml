import QtQuick
import ".."

// The picker's hex field: typing previews each valid colour, Enter or leaving
// commits (an invalid entry falls back to the colour), Escape closes the
// picker restoring the colour it opened with.
Item {
    id: hexField

    property ColorWell well

    implicitHeight: 26

    function settle() {
        if (!well.setHex(well.hexText, true)) well.hexText = well.draft;
        input.text = Qt.binding(() => hexField.well.hexText);
    }

    Rectangle {
        visible: input.activeFocus
        x: -3
        y: -3
        width: parent.width + 6
        height: parent.height + 6
        radius: Style.controlRadius + 3
        color: "transparent"
        border.width: 3
        border.color: Style.accentSoft
    }
    Box {
        anchors.fill: parent
        radius: Style.controlRadius
        color: Style.fieldBg
        borderWidth: 1
        borderColor: input.activeFocus ? Style.accentLine : Qt.rgba(1, 1, 1, 0.08)
    }
    BoxShadow {
        box: Qt.rect(1, 1, hexField.width - 2, hexField.height - 2)
        radius: Style.controlRadius - 1
        insetShadow: true
        offsetY: 1
        blur: 1.5
        color: Qt.rgba(0, 0, 0, 0.18)
    }
    TextInput {
        id: input
        x: 1 + 8
        width: hexField.width - 2 - 16
        height: hexField.height
        verticalAlignment: TextInput.AlignVCenter
        color: Style.inkHi
        selectionColor: Style.accent
        selectedTextColor: "white"
        renderType: Text.QtRendering
        font.hintingPreference: Font.PreferNoHinting
        font.family: Style.fontMono
        // 11.5 px: pixelSize is whole px; Qt's logical DPI is 96 (0.75 pt per px)
        font.pointSize: 11.5 * 0.75
        font.weight: Font.DemiBold
        font.letterSpacing: 0.345
        font.capitalization: Font.AllUppercase
        font.features: { "zero": 1 }
        maximumLength: 7
        clip: true
        text: hexField.well.hexText
        onTextEdited: {
            hexField.well.hexText = text.toUpperCase();
            hexField.well.setHex(hexField.well.hexText, false);
        }
        activeFocusOnTab: true
        onActiveFocusChanged: if (!activeFocus) hexField.settle()
        Keys.onReturnPressed: { hexField.settle(); selectAll(); }
        Keys.onEnterPressed: { hexField.settle(); selectAll(); }
        Keys.onEscapePressed: hexField.well.hide(false)
    }
}
