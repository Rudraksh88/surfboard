import QtQuick
import "../lib/slider-value.mjs" as Slider
import "../lib/keyboard.mjs" as Kb
import ".."

// The macOS slider as the page styled its range input: 4 px track with the
// accent fill, a 19 px light knob with two soft shadows. A press anywhere puts
// the knob's centre under the pointer and snaps to the step, as WebKit does.
// A Tab stop: the arrows step, Page Up/Down move a tenth, Home/End go to the
// ends, each key a move and its release as WebKit sends input and change per
// key (so nothing waits on a timer), and the knob wears the ring.
Item {
    id: slider
    objectName: "valueSlider"

    property real value: 0
    property real min: 0
    property real max: 100
    property real step: 1
    readonly property bool collapsed: Slider.collapsed(min, max)
    readonly property real knob: 19
    readonly property real fill: Slider.fill(value, min, max)
    property bool changedDuringPress: false
    signal pressed()
    signal moved(real value)
    // the range input's `change`: a press that moved the value ended
    signal released(bool changed)

    implicitWidth: 158
    implicitHeight: 20
    enabled: !collapsed
    opacity: enabled ? 1 : 0.4
    activeFocusOnTab: true
    Keys.onPressed: event => {
        const next = Kb.rangeKey(KeyFocus.action(event), slider.value, slider.min, slider.max, slider.step);
        if (next === null) return;
        // at an end the key is still the slider's, not the page's scroll
        event.accepted = true;
        KeyFocus.key();
        if (next === slider.value || !slider.visible) return;
        slider.moved(next);
        slider.released(true);
    }

    Rectangle {
        y: 8
        width: slider.width
        height: 4
        radius: 2
        color: Qt.rgba(1, 1, 1, 0.1)
    }
    // the fill was a hard-edged gradient inside the rounded track
    Rectangle {
        y: 8
        width: slider.width * slider.fill
        height: 4
        topLeftRadius: 2
        bottomLeftRadius: 2
        topRightRadius: width > slider.width - 2 ? 2 : 0
        bottomRightRadius: topRightRadius
        color: Style.accent
        visible: width > 0
    }
    Item {
        id: knob
        x: slider.fill * (slider.width - slider.knob)
        y: 0.5
        width: slider.knob
        height: slider.knob

        BoxShadow {
            box: Qt.rect(0, 0, knob.width, knob.height)
            radius: knob.width / 2
            offsetY: 2
            blur: 5
            color: Qt.rgba(0, 0, 0, 0.25)
        }
        BoxShadow {
            box: Qt.rect(0, 0, knob.width, knob.height)
            radius: knob.width / 2
            offsetY: 0.5
            blur: 1
            color: Qt.rgba(0, 0, 0, 0.35)
        }
        // first in the page's shadow list, so over the other two
        FocusRing {
            box: Qt.rect(0, 0, knob.width, knob.height)
            radius: knob.width / 2
            spread: 3.5
            focused: slider.activeFocus
        }
        Rectangle {
            anchors.fill: parent
            radius: width / 2
            color: area.pressed ? "#d6d6da" : "#e8e8ea"
            border.width: 0.5
            border.color: Qt.rgba(0, 0, 0, 0.12)
        }
    }

    MouseArea {
        id: area
        anchors.fill: parent
        preventStealing: true
        function track(x) {
            const next = Slider.valueAt(x, slider.width, slider.knob, slider.min, slider.max, slider.step);
            if (next !== slider.value) {
                slider.changedDuringPress = true;
                slider.moved(next);
            }
        }
        onPressed: mouse => {
            slider.forceActiveFocus();
            slider.changedDuringPress = false;
            slider.pressed();
            track(mouse.x);
        }
        onPositionChanged: mouse => track(mouse.x)
        onReleased: slider.released(slider.changedDuringPress)
        onCanceled: slider.released(slider.changedDuringPress)
    }
}
