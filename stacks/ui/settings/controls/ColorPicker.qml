import QtQuick
import "../lib/overlay-place.mjs" as Place
import ".."

// The colour picker popover (ColorPicker.svelte): saturation/brightness field,
// hue strip, hex field and presets. It lives in the overlay layer; its well
// (ColorWell) owns the colour state. It scales in from 97.5 % and 2 px over
// 130 ms (cubic out), and back out the same way when closed. Tab cycles its
// own controls (KeyFocus keeps to a `keyScope` overlay): the field, the hue,
// the hex field and the presets; Return on the field or the hue closes it.
Item {
    id: picker

    property ColorWell well
    readonly property Item anchor: well
    readonly property bool keyScope: true
    property bool above: false
    property real shown: 0
    readonly property var presets: ["#FFFFFF", "#D1D1D6", "#8E8E93", "#3A3A3C", "#000000", "#FF453A",
        "#FF9F0A", "#FFD60A", "#30D158", "#64D2FF", "#0A84FF", "#5E5CE6", "#BF5AF2", "#FF375F"]
    readonly property real inner: Place.PICKER_WIDTH - 2 - 24

    // the overlay protocol: a press outside commits, Escape restores
    function close() { well.hide(true); }
    function cancel() { well.hide(false); }
    function leave() {
        // End the gesture before disabling input: cancellation of its grab
        // must not commit, and a later release must not undo Escape's restore.
        field.dragging = false;
        enabled = false;
        entering.stop();
        leaving.start();
    }

    width: Place.PICKER_WIDTH
    height: content.height + 24 + 2
    opacity: shown
    transform: [
        Scale {
            origin.x: picker.width * 0.85
            origin.y: picker.above ? picker.height : 0
            xScale: 0.975 + 0.025 * picker.shown
            yScale: xScale
        },
        Translate { y: (picker.above ? 2 : -2) * (1 - picker.shown) }
    ]

    Component.onCompleted: {
        const r = well.mapToItem(parent, 0, 0, well.width, well.height);
        const at = Place.pickerPlacement(r, { width: parent.width, height: parent.height });
        x = at.x;
        y = at.y;
        above = at.above;
        entering.start();
        field.forceActiveFocus();
    }
    NumberAnimation { id: entering; target: picker; property: "shown"; from: 0; to: 1; duration: 130; easing.type: Easing.OutCubic }
    SequentialAnimation {
        id: leaving
        NumberAnimation { target: picker; property: "shown"; to: 0; duration: 130; easing.type: Easing.OutCubic }
        ScriptAction { script: picker.destroy() }
    }

    BoxShadow {
        box: Qt.rect(0, 0, picker.width, picker.height)
        radius: 11
        offsetY: 18
        blur: 48
        color: Qt.rgba(0, 0, 0, 0.46)
    }
    BoxShadow {
        box: Qt.rect(0, 0, picker.width, picker.height)
        radius: 11
        offsetY: 3
        blur: 10
        color: Qt.rgba(0, 0, 0, 0.34)
    }
    Box {
        anchors.fill: parent
        radius: 11
        color: Qt.rgba(34 / 255, 35 / 255, 40 / 255, 0.96)
        borderWidth: 1
        borderColor: Qt.rgba(1, 1, 1, 0.11)
    }
    BoxShadow {
        box: Qt.rect(1, 1, picker.width - 2, picker.height - 2)
        radius: 10
        insetShadow: true
        offsetY: 0.5
        color: Qt.rgba(1, 1, 1, 0.1)
    }
    // presses inside never reach the dismissal catcher
    MouseArea {
        anchors.fill: parent
    }

    Column {
        id: content
        x: 13
        y: 13
        width: picker.inner
        spacing: 11

        // saturation (x) and brightness (y) over the hue
        Item {
            id: field
            objectName: "saturationField"
            width: picker.inner
            height: 142
            property bool dragging: false
            readonly property bool ringed: activeFocus && KeyFocus.visible
            activeFocusOnTab: true

            function update(px, py) {
                picker.well.setHsv({ h: picker.well.hsv.h, s: px / width, v: 1 - py / height }, false);
            }
            Keys.onReturnPressed: { KeyFocus.key(); picker.close(); }
            Keys.onEnterPressed: { KeyFocus.key(); picker.close(); }
            Keys.onPressed: event => {
                const step = (event.modifiers & Qt.ShiftModifier) ? 0.1 : 0.01;
                const hsv = picker.well.hsv;
                let next = null;
                if (event.key === Qt.Key_Left) next = { h: hsv.h, s: hsv.s - step, v: hsv.v };
                else if (event.key === Qt.Key_Right) next = { h: hsv.h, s: hsv.s + step, v: hsv.v };
                else if (event.key === Qt.Key_Up) next = { h: hsv.h, s: hsv.s, v: hsv.v + step };
                else if (event.key === Qt.Key_Down) next = { h: hsv.h, s: hsv.s, v: hsv.v - step };
                if (!next) return;
                event.accepted = true;
                KeyFocus.key();
                picker.well.setHsv(next, true);
            }

            Item {
                anchors.fill: parent
                clip: true
                Rectangle {
                    anchors.fill: parent
                    radius: 7
                    color: Qt.hsva(picker.well.hsv.h / 360, 1, 1, 1)
                }
                Rectangle {
                    anchors.fill: parent
                    radius: 7
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: "#ffffffff" }
                        GradientStop { position: 1; color: "#00ffffff" }
                    }
                }
                Rectangle {
                    anchors.fill: parent
                    radius: 7
                    gradient: Gradient {
                        GradientStop { position: 0; color: "#00000000" }
                        GradientStop { position: 1; color: "#ff000000" }
                    }
                }
                Item {
                    id: thumb
                    x: picker.well.hsv.s * field.width - width / 2
                    y: (1 - picker.well.hsv.v) * field.height - height / 2
                    width: 15
                    height: 15
                    BoxShadow {
                        box: Qt.rect(0, 0, thumb.width, thumb.height)
                        radius: 7.5
                        offsetY: 2
                        blur: 5
                        color: Qt.rgba(0, 0, 0, 0.42)
                    }
                    Rectangle {
                        x: -1
                        y: -1
                        width: thumb.width + 2
                        height: thumb.height + 2
                        radius: width / 2
                        color: "transparent"
                        border.width: 1
                        border.color: Qt.rgba(0, 0, 0, 0.62)
                    }
                    Box {
                        anchors.fill: parent
                        radius: width / 2
                        color: picker.well.draft
                        borderWidth: 2
                        borderColor: "white"
                    }
                }
            }
            // :focus-visible lifts the inner hairline from 12 to 16 %
            FocusRing {
                box: Qt.rect(0, 0, field.width, field.height)
                radius: 7
                focused: field.activeFocus
            }
            Swatch {
                anchors.fill: parent
                radius: 7
                color: "transparent"
                innerRing: Qt.rgba(1, 1, 1, field.ringed ? 0.16 : 0.12)
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.CrossCursor
                preventStealing: true
                onPressed: mouse => {
                    field.forceActiveFocus();
                    field.dragging = true;
                    field.update(mouse.x, mouse.y);
                }
                onPositionChanged: mouse => { if (field.dragging) field.update(mouse.x, mouse.y); }
                onReleased: mouse => {
                    if (!field.dragging) return;
                    field.update(mouse.x, mouse.y);
                    field.dragging = false;
                    picker.well.commitDraft();
                }
                onCanceled: {
                    if (!field.dragging) return;
                    field.dragging = false;
                    picker.well.commitDraft();
                }
            }
        }

        HueStrip {
            width: picker.inner
            onCloseRequested: picker.close()
            hue: picker.well.hsv.h
            onMoved: hue => picker.well.setHsv({ h: hue, s: picker.well.hsv.s, v: picker.well.hsv.v }, false)
            onReleased: picker.well.commitDraft()
        }

        // swatch, "Hex", the field
        Item {
            width: picker.inner
            height: 32
            Swatch {
                anchors.verticalCenter: parent.verticalCenter
                width: 24
                height: 24
                radius: 6
                color: picker.well.draft
            }
            UiText {
                id: hexLabel
                x: 24 + 8
                anchors.verticalCenter: parent.verticalCenter
                text: "Hex"
                color: Style.ink
                font.pixelSize: 11
                font.weight: Style.labelWeight
                elide: Text.ElideNone
            }
            HexField {
                x: hexLabel.x + hexLabel.implicitWidth + 8
                width: picker.inner - x
                anchors.verticalCenter: parent.verticalCenter
                well: picker.well
            }
        }

        Grid {
            columns: 7
            columnSpacing: 8
            rowSpacing: 8
            topPadding: 1
            Repeater {
                model: picker.presets
                Item {
                    id: cell
                    required property string modelData
                    // too dark for the panel: a white mark and a white ring
                    readonly property bool dark: modelData === "#3A3A3C" || modelData === "#000000"
                    width: (picker.inner - 6 * 8) / 7
                    height: 24
                    Item {
                        id: dot
                        x: (cell.width - 24) / 2
                        width: 24
                        height: 24
                        // :focus-visible: the soft ring stands in for the dark
                        // outer one and the inner hairline lifts to 22 %
                        readonly property bool ringed: activeFocus && KeyFocus.visible
                        activeFocusOnTab: true
                        Keys.onPressed: event => {
                            if (KeyFocus.activation(event, dot)) picker.well.setHex(cell.modelData, true);
                        }
                        scale: chip.containsMouse ? 1.09 : 1
                        Behavior on scale { NumberAnimation { duration: 100; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
                        // in the preset's own colour (white for the dark ones) at
                        // the ring's alpha: the accent halo was hard to see
                        // beside the swatches
                        FocusRing {
                            box: Qt.rect(0, 0, dot.width, dot.height)
                            radius: 12
                            color: {
                                const preset = cell.dark ? Qt.color("white") : Qt.color(cell.modelData);
                                return Qt.rgba(preset.r, preset.g, preset.b, Style.accentSoft.a);
                            }
                            focused: dot.activeFocus
                        }
                        Swatch {
                            anchors.fill: parent
                            radius: 12
                            color: cell.modelData
                            innerRing: Qt.rgba(1, 1, 1, dot.ringed ? 0.22 : 0.18)
                            outerRing: dot.ringed ? "transparent" : Qt.rgba(0, 0, 0, 0.7)
                        }
                        Rectangle {
                            visible: cell.modelData === picker.well.draft
                            anchors.centerIn: parent
                            width: 10
                            height: 10
                            radius: 5
                            color: cell.dark ? "#a0ffffff" : "#a0000000"
                        }
                        MouseArea {
                            id: chip
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: picker.well.setHex(cell.modelData, true)
                        }
                    }
                }
            }
        }
    }
}
