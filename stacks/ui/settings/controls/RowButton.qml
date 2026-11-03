import QtQuick
import ".."

// The 26 px push button of the Presets and Updates rows (.push-button there):
// 11 px padding, an optional 12 px icon 6 px before the label, the control
// fill and shadows. Hover lightens it at once (no transition, no pressed
// shade); disabled it fades to 42 % and takes no pointer, hover included (a
// disabled Qt item still sees hover, so the hover state checks `enabled`). A
// Tab stop; Space or Return clicks it.
Item {
    id: button

    property string text
    // an assets/icons name: white ones take the label's ink as opacity
    property string icon
    property real iconOpacity: 0.85
    property string tip
    signal clicked()

    readonly property bool lit: area.containsMouse && enabled

    // WebKit sizes the button from the label in its 1/64 px layout units
    implicitWidth: 11 + (icon ? 12 + 6 : 0) + Math.ceil(label.implicitWidth * 64) / 64 + 11
    implicitHeight: 26
    opacity: enabled ? 1 : 0.42
    activeFocusOnTab: true
    Keys.onPressed: event => { if (KeyFocus.activation(event, button)) button.clicked(); }

    FocusRing {
        box: Qt.rect(0, 0, button.width, button.height)
        radius: Style.controlRadius
        focused: button.activeFocus
    }
    BoxShadow {
        box: Qt.rect(0, 0, button.width, button.height)
        radius: Style.controlRadius
        offsetY: 0.5
        blur: 1.5
        color: Qt.rgba(0, 0, 0, 0.18)
    }
    Rectangle {
        anchors.fill: parent
        radius: Style.controlRadius
        color: button.lit ? Qt.rgba(1, 1, 1, 0.14) : Style.controlBg
    }
    // inset 0 0.5px 0 rgba(255, 255, 255, 0.08): a top highlight
    BoxShadow {
        box: Qt.rect(0, 0, button.width, button.height)
        radius: Style.controlRadius
        insetShadow: true
        offsetY: 0.5
        color: Qt.rgba(1, 1, 1, 0.08)
    }

    Icon {
        visible: button.icon !== ""
        x: 11
        y: (button.height - height) / 2
        name: button.icon
        size: 12
        opacity: button.iconOpacity
    }
    UiText {
        id: label
        x: 11 + (button.icon ? 12 + 6 : 0)
        y: (button.height - height) / 2
        text: button.text
        font.pixelSize: 12
        font.weight: Style.labelWeight
        elide: Text.ElideNone
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        onPressed: button.forceActiveFocus()
        onClicked: if (button.enabled) button.clicked()
        Tip { text: button.enabled ? button.tip : "" }
    }
}
