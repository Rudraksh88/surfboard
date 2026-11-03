import QtQuick
import "../lib/keyboard.mjs" as Kb
import ".."

// The picker's hue range (0..359, step 1): a rainbow pill with a 10 x 22
// outlined thumb whose centre follows the pointer, as WebKit's range input.
// A Tab stop with the range input's keys; each key moves and commits.
Item {
    id: strip

    property real hue: 0
    property bool changedDuringPress: false
    signal moved(real hue)
    signal released()
    signal closeRequested()

    implicitHeight: 18
    readonly property real thumbWidth: 10
    // :focus-visible: the ring in place of the thumb's drop shadow
    readonly property bool ringed: activeFocus && KeyFocus.visible

    activeFocusOnTab: true
    Keys.onReturnPressed: { KeyFocus.key(); strip.closeRequested(); }
    Keys.onEnterPressed: { KeyFocus.key(); strip.closeRequested(); }
    Keys.onPressed: event => {
        const next = Kb.rangeKey(KeyFocus.action(event), strip.hue, 0, 359, 1);
        if (next === null) return;
        event.accepted = true;
        KeyFocus.key();
        if (next === strip.hue) return;
        strip.moved(next);
        strip.released();
    }

    Rectangle {
        anchors.fill: parent
        radius: 9
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: "#ff0000" }
            GradientStop { position: 1 / 6; color: "#ffff00" }
            GradientStop { position: 2 / 6; color: "#00ff00" }
            GradientStop { position: 3 / 6; color: "#00ffff" }
            GradientStop { position: 4 / 6; color: "#0000ff" }
            GradientStop { position: 5 / 6; color: "#ff00ff" }
            GradientStop { position: 1; color: "#ff0000" }
        }
    }
    Swatch {
        anchors.fill: parent
        radius: 9
        color: "transparent"
        innerRing: Qt.rgba(1, 1, 1, 0.12)
        outerRing: Qt.rgba(0, 0, 0, 0.6)
    }
    Item {
        id: thumb
        x: Math.min(359, Math.max(0, strip.hue)) / 359 * (strip.width - strip.thumbWidth)
        y: -2
        width: strip.thumbWidth
        height: 22
        BoxShadow {
            visible: !strip.ringed
            box: Qt.rect(0, 0, thumb.width, thumb.height)
            radius: 5
            offsetY: 2
            blur: 5
            color: Qt.rgba(0, 0, 0, 0.35)
        }
        FocusRing {
            box: Qt.rect(0, 0, thumb.width, thumb.height)
            radius: 5
            focused: strip.activeFocus
        }
        Rectangle {
            x: -1
            y: -1
            width: thumb.width + 2
            height: thumb.height + 2
            radius: 6
            color: "transparent"
            border.width: 1
            border.color: Qt.rgba(0, 0, 0, 0.62)
        }
        Rectangle {
            anchors.fill: parent
            radius: 5
            color: "transparent"
            border.width: 2
            border.color: "white"
        }
    }
    MouseArea {
        anchors.fill: parent
        preventStealing: true
        function track(x) {
            const travel = strip.width - strip.thumbWidth;
            const t = travel > 0 ? Math.max(0, Math.min(1, (x - strip.thumbWidth / 2) / travel)) : 0;
            const next = Math.round(t * 359);
            if (next !== strip.hue) {
                strip.changedDuringPress = true;
                strip.moved(next);
            }
        }
        onPressed: mouse => {
            strip.forceActiveFocus();
            strip.changedDuringPress = false;
            track(mouse.x);
        }
        onPositionChanged: mouse => track(mouse.x)
        onReleased: if (strip.changedDuringPress) strip.released()
    }
}
