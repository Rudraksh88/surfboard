import QtQuick
import "../lib/overlay-place.mjs" as Place
import "../lib/keyboard.mjs" as Kb
import ".."

// The pop-up button's menu (kit menu: translucent panel, checkmark gutter,
// 24 px items), opened in the overlay layer with the selected item over the
// button. The current item is highlighted from the start; hovering moves the
// highlight (macOS menus snap, no fade). It takes the keyboard while open, as
// a macOS menu does: Up/Down and Home/End move the highlight, typing selects
// by label, Return or Space chooses, Escape closes; other keys do nothing.
// Closing gives focus back to the button if the menu had it.
Item {
    id: menu

    property Item anchor
    property var options: []
    property var value
    // the hovered option's value, or undefined
    property var hovered
    signal chosen(var value)
    signal closing()

    readonly property var highlighted: hovered !== undefined ? hovered : value
    readonly property int highlightIndex: {
        for (let i = 0; i < options.length; i++)
            if (options[i].value === highlighted) return i;
        return -1;
    }
    // type-select's letters so far; a pause starts over
    property string typed: ""
    readonly property int selected: {
        for (let i = 0; i < options.length; i++)
            if (options[i].value === value) return i;
        return 0;
    }
    // the widest item: checkmark gutter, label, trailing pad
    readonly property real itemsWidth: {
        let widest = 0;
        for (let i = 0; i < options.length; i++)
            widest = Math.max(widest, Style.labelMetrics.advanceWidth(options[i].label));
        return 4 + 14 + 5 + Math.ceil(widest) + 10;
    }

    function cancel() {
        close();
    }
    function close() {
        if (menu.activeFocus && anchor) anchor.forceActiveFocus();
        closing();
        Overlays.closed(menu);
        menu.destroy();
    }
    function choose(value) {
        menu.close();
        menu.chosen(value);
    }
    function place() {
        if (!anchor || !parent) return;
        const r = anchor.mapToItem(parent, 0, 0, anchor.width, anchor.height);
        const at = Place.menuPlacement(r, selected, options.length, itemsWidth + 2 * Place.MENU_PAD + 2,
                                       { width: parent.width, height: parent.height });
        x = at.x;
        y = at.y;
        width = at.width;
        height = at.height;
    }
    Component.onCompleted: {
        place();
        forceActiveFocus();
    }

    Keys.onPressed: event => {
        event.accepted = true;
        if (event.key === Qt.Key_Escape) {
            KeyFocus.key();
            menu.cancel();
            return;
        }
        if (KeyFocus.activation(event, menu)) {
            if (menu.highlightIndex >= 0) menu.choose(menu.options[menu.highlightIndex].value);
            return;
        }
        const index = Kb.listStep(KeyFocus.action(event), menu.highlightIndex, menu.options.length);
        if (index !== null) {
            menu.hovered = menu.options[index].value;
            return;
        }
        if (event.text.length === 1 && event.text.trim() !== ""
                && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))) {
            menu.typed += event.text;
            typePause.restart();
            const found = Kb.typeSelect(menu.options.map(option => option.label), menu.typed, menu.highlightIndex);
            if (found >= 0) menu.hovered = menu.options[found].value;
        }
    }
    Timer {
        id: typePause
        interval: 1000
        onTriggered: menu.typed = ""
    }

    opacity: 0
    NumberAnimation on opacity { from: 0; to: 1; duration: 120; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.cssEaseOut }

    BoxShadow {
        box: Qt.rect(0, 0, menu.width, menu.height)
        radius: 8
        offsetY: 10
        blur: 34
        color: Qt.rgba(0, 0, 0, 0.42)
    }
    BoxShadow {
        box: Qt.rect(0, 0, menu.width, menu.height)
        radius: 8
        offsetY: 2
        blur: 8
        color: Qt.rgba(0, 0, 0, 0.3)
    }
    // rgba(38, 39, 43, 0.94) over a 24 px backdrop blur in the page; WebKit
    // composites that backdrop over black on the translucent window, so the
    // menu came out opaque (37, 38, 41) in the rig A/B and nothing showed
    // through. Qt Quick has no backdrop; the measured colour stands in.
    Box {
        anchors.fill: parent
        radius: 8
        color: Qt.rgba(37 / 255, 38 / 255, 41 / 255, 1)
        borderWidth: 1
        borderColor: Qt.rgba(1, 1, 1, 0.1)
    }
    BoxShadow {
        box: Qt.rect(1, 1, menu.width - 2, menu.height - 2)
        radius: 7
        insetShadow: true
        offsetY: 0.5
        color: Qt.rgba(1, 1, 1, 0.09)
    }

    // swallow presses between items so they don't reach the catcher
    MouseArea {
        anchors.fill: parent
    }

    Column {
        x: 1 + Place.MENU_PAD
        y: 1 + Place.MENU_PAD
        width: menu.width - 2 - 2 * Place.MENU_PAD

        Repeater {
            model: menu.options
            Item {
                id: item
                required property var modelData
                readonly property bool lit: modelData.value === menu.highlighted
                width: parent.width
                height: Place.MENU_ITEM_HEIGHT

                Rectangle {
                    anchors.fill: parent
                    radius: 5
                    color: Style.accent
                    visible: item.lit
                }
                Icon {
                    x: 4 + (14 - width) / 2
                    anchors.verticalCenter: parent.verticalCenter
                    folder: "glyphs"
                    name: "menu-check"
                    size: 10
                    visible: item.modelData.value === menu.value
                    opacity: item.lit ? 1 : 0.85
                }
                UiText {
                    x: 4 + 14 + 5
                    anchors.verticalCenter: parent.verticalCenter
                    text: item.modelData.label
                    color: item.lit ? "white" : Style.inkHi
                    font.weight: Style.labelWeight
                    elide: Text.ElideNone
                }
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    onEntered: menu.hovered = item.modelData.value
                    onExited: if (menu.hovered === item.modelData.value) menu.hovered = undefined
                    onClicked: menu.choose(item.modelData.value)
                }
            }
        }
    }
}
