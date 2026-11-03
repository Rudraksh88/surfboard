import QtQuick
import ".."

// The macOS pop-up button (kit: 24 px, radius 6, 12 px text inset, stacked
// chevrons) with its in-window menu (PopupMenu), as PopupButton.svelte. A Tab
// stop: Space, Return, Up or Down opens the menu, which then has the keys.
Item {
    id: button

    property var value
    // [{ value, label }]
    property var options: []
    property bool compact: false
    signal chosen(var value)

    property PopupMenu menu: null
    readonly property bool open: menu !== null
    readonly property int selected: {
        for (let i = 0; i < options.length; i++)
            if (options[i].value === value) return i;
        return -1;
    }

    // WebKit sizes the button from the label's advance in its 1/64 px layout
    // units (a whole px made "Dodge windows" 0.9 px wider than the page's)
    implicitWidth: Math.max(compact ? 76 : 110, 12 + Math.ceil(label.implicitWidth * 64) / 64 + 8 + 20 + 2)
    implicitHeight: compact ? 22 : 24
    activeFocusOnTab: true
    Keys.onPressed: event => {
        let opens = KeyFocus.activation(event, button);
        const action = KeyFocus.action(event);
        if (action === "up" || action === "down") {
            event.accepted = true;
            KeyFocus.key();
            opens = !event.isAutoRepeat && button.visible;
        }
        if (opens && !button.open) button.toggle(true);
    }

    function toggle(keyboard = false) {
        if (menu) {
            menu.close();
            return;
        }
        Overlays.opening(button, keyboard);
        menu = menuComponent.createObject(Overlays.layer, { anchor: button });
        Overlays.opened(menu);
    }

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
        color: area.containsMouse || button.open ? Qt.rgba(1, 1, 1, 0.13) : Style.controlBg
        Behavior on color { ColorAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.easeOut } }
    }
    // inset 0 0.5px 0 rgba(255, 255, 255, 0.08): a top highlight
    BoxShadow {
        box: Qt.rect(0, 0, button.width, button.height)
        radius: Style.controlRadius
        insetShadow: true
        offsetY: 0.5
        color: Qt.rgba(1, 1, 1, 0.08)
    }

    UiText {
        id: label
        x: 12
        width: button.width - 12 - 8 - 20 - 2
        anchors.verticalCenter: parent.verticalCenter
        text: button.selected >= 0 ? button.options[button.selected].label : ""
        font.pixelSize: button.compact ? 12 : 13
        font.weight: Style.labelWeight
    }
    Icon {
        x: button.width - 2 - 20 + (20 - width) / 2
        anchors.verticalCenter: parent.verticalCenter
        folder: "glyphs"
        name: "popup-chevrons"
        width: 11
        height: 13
        opacity: 0.85
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        onPressed: button.forceActiveFocus()
        onClicked: button.toggle()
    }

    Component {
        id: menuComponent
        PopupMenu {
            options: button.options
            value: button.value
            onChosen: value => {
                if (value !== button.value) button.chosen(value);
            }
            onClosing: button.menu = null
        }
    }
    Component.onDestruction: if (menu) menu.close()
}
