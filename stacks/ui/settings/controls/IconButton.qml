import QtQuick
import ".."

// The 26 px icon button of a preset row (.icon-button): the push button's
// fill and shadows around a 13 px icon. Hover lightens it at once; a danger
// button turns its icon red over a red tint instead. A Tab stop; Space or
// Return clicks it.
Item {
    id: button

    property string icon
    property bool danger: false
    property string tip
    signal clicked()

    readonly property bool lit: area.containsMouse && enabled

    implicitWidth: 26
    implicitHeight: 26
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
        color: !button.lit ? Style.controlBg
            : button.danger ? Qt.rgba(1, 92 / 255, 96 / 255, 0.12) : Qt.rgba(1, 1, 1, 0.14)
    }
    BoxShadow {
        box: Qt.rect(0, 0, button.width, button.height)
        radius: Style.controlRadius
        insetShadow: true
        offsetY: 0.5
        color: Qt.rgba(1, 1, 1, 0.08)
    }

    Icon {
        x: (button.width - size) / 2
        y: (button.height - size) / 2
        visible: !(button.danger && button.lit)
        name: button.icon
        size: 13
        opacity: 0.85
    }
    // #ff696e, opaque (assets/icons/<name>-danger.svg)
    Icon {
        x: (button.width - size) / 2
        y: (button.height - size) / 2
        visible: button.danger && button.lit
        name: button.danger ? button.icon + "-danger" : ""
        size: 13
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
