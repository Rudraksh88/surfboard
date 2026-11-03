import QtQuick
import "../lib/color.mjs" as Color
import ".."

// The colour well and its picker's state (ColorPicker.svelte): the well shows
// the colour and opens the picker (ColorPicker.qml) in the overlay layer.
// Edits preview live; a drag's end, a hue change, Enter, a preset or closing
// the picker commits; Escape restores the colour it opened with. A Tab stop:
// Space or Return opens the picker, and closing it brings focus back here when
// the picker had it.
Item {
    id: well

    property string value: "#000000"
    signal preview(string color)
    signal commit(string color)

    property string draft: "#000000"
    property string lastCommitted: "#000000"
    property string hexText: "#000000"
    property var hsv: ({ h: 0, s: 0, v: 0 })
    property ColorPicker picker: null
    readonly property bool open: picker !== null
    // the page's `.color-well:focus-visible, .color-well.open`
    readonly property bool lit: open || (activeFocus && KeyFocus.visible)

    implicitWidth: Math.max(112, 1 + 5 + 16 + 8 + Math.ceil(hex.implicitWidth) + 8 + 4 + 11 + 1)
    implicitHeight: 26
    activeFocusOnTab: true
    Keys.onPressed: event => { if (KeyFocus.activation(event, well) && !well.open) well.show(true); }

    function adopt(color) {
        draft = color;
        lastCommitted = color;
        hexText = color;
        hsv = Color.hexToHsv(color);
    }
    function sync() {
        const canonical = Color.normalizeHexColor(value, draft);
        if (!open && canonical !== draft) adopt(canonical);
    }
    onValueChanged: sync()
    Component.onCompleted: sync()

    function show(keyboard = false) {
        adopt(Color.normalizeHexColor(value, draft));
        Overlays.opening(well, keyboard);
        picker = pickerComponent.createObject(Overlays.layer, { well: well });
        Overlays.opened(picker);
    }
    function commitDraft() {
        if (draft === lastCommitted) return;
        lastCommitted = draft;
        commit(draft);
    }
    // closing commits; Escape (`commitIt` false) puts the opening colour back
    function hide(commitIt) {
        if (!picker) return;
        if (commitIt) {
            commitDraft();
        } else if (draft !== lastCommitted) {
            draft = lastCommitted;
            hexText = lastCommitted;
            hsv = Color.hexToHsv(lastCommitted);
            preview(lastCommitted);
        }
        const closing = picker;
        const hadFocus = KeyFocus.within(well.Window.activeFocusItem, closing);
        picker = null;
        Overlays.closed(closing);
        closing.leave();
        if (!commitIt || hadFocus) well.forceActiveFocus();
    }
    function setHsv(next, commitIt) {
        hsv = {
            h: ((Number(next.h) || 0) % 360 + 360) % 360,
            s: Math.max(0, Math.min(1, Number(next.s) || 0)),
            v: Math.max(0, Math.min(1, Number(next.v) || 0)),
        };
        const color = Color.hsvToHex(hsv);
        if (color !== draft) {
            draft = color;
            hexText = color;
            preview(color);
        }
        if (commitIt) commitDraft();
    }
    function setHex(color, commitIt) {
        const next = Color.parseHexColor(color);
        if (!next) return false;
        hexText = next;
        if (next !== draft) {
            draft = next;
            hsv = Color.hexToHsv(next);
            preview(next);
        }
        if (commitIt) commitDraft();
        return true;
    }

    // focus ring + accent border while open (0 0 0 3px accent-soft)
    Rectangle {
        visible: well.lit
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
        color: area.containsMouse || well.open ? Qt.rgba(1, 1, 1, 0.04) : Style.fieldBg
        borderWidth: 1
        borderColor: well.lit ? Style.accentLine : Qt.rgba(1, 1, 1, 0.08)
        Behavior on color { ColorAnimation { duration: 120; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
        Behavior on borderColor { ColorAnimation { duration: 120; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
    }
    // inset shadows sit inside the border (the padding box)
    BoxShadow {
        box: Qt.rect(1, 1, well.width - 2, well.height - 2)
        radius: Style.controlRadius - 1
        insetShadow: true
        offsetY: 1
        blur: 1.5
        color: Qt.rgba(0, 0, 0, 0.18)
    }

    Swatch {
        x: 1 + 5
        anchors.verticalCenter: parent.verticalCenter
        width: 16
        height: 16
        radius: 3
        color: well.draft
    }
    UiText {
        id: hex
        x: 1 + 5 + 16 + 8
        anchors.verticalCenter: parent.verticalCenter
        text: well.draft
        font.family: Style.fontMono
        font.pixelSize: 11
        font.weight: Font.DemiBold
        font.letterSpacing: 0.33
        font.features: { "tnum": 1, "zero": 1 }
        elide: Text.ElideNone
    }
    Icon {
        x: hex.x + hex.implicitWidth + 8 + 4
        y: (well.height - height) / 2 - 1
        folder: "glyphs"
        name: "well-chevron"
        size: 11
        opacity: 0.28
        rotation: well.open ? 180 : 0
        Behavior on rotation { NumberAnimation { duration: 120; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        onPressed: well.forceActiveFocus()
        onClicked: well.open ? well.hide(true) : well.show()
    }

    Component {
        id: pickerComponent
        ColorPicker {}
    }
    // a row going away with its picker open keeps the edit
    Component.onDestruction: {
        if (picker) {
            commitDraft();
            Overlays.closed(picker);
            picker.destroy();
        }
    }
}
