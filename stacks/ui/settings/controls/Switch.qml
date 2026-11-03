import QtQuick
import ".."

// NSSwitch as the page drew it: the track fades to the accent over 160 ms,
// the knob travels 18 px over 180 ms, and a press stretches it 10 % towards
// where it will go.
Item {
    id: toggle

    property bool checked: false
    property bool pressed: false
    // its row has keyboard focus: 0 0 0 3.5px accent-soft
    property bool focusRing: false

    implicitWidth: 54
    implicitHeight: 24

    FocusRing {
        box: Qt.rect(0, 0, toggle.width, toggle.height)
        radius: toggle.height / 2
        spread: 3.5
        focused: toggle.focusRing
    }
    Box {
        anchors.fill: parent
        radius: height / 2
        color: toggle.checked ? Style.accent : Qt.rgba(1, 1, 1, 0.1)
        borderWidth: 1
        borderColor: Qt.rgba(1, 1, 1, 0.1)
        Behavior on color { ColorAnimation { duration: 160; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
    }

    Item {
        id: knob
        // scaleX(1.1) about the knob's left edge when off, its right when on
        readonly property real stretch: toggle.pressed ? 3 : 0
        x: 3 + (toggle.checked ? 18 - stretch : 0)
        y: 3
        width: 30 + stretch
        height: 18
        Behavior on x { NumberAnimation { duration: 180; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.toggleKnob } }
        Behavior on width { NumberAnimation { duration: 180; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.toggleKnob } }

        BoxShadow {
            box: Qt.rect(0, 0, knob.width, knob.height)
            radius: 9
            offsetY: 1
            blur: 10
            spread: 2
            color: Qt.rgba(0, 0, 0, toggle.checked && toggle.pressed ? 0.3 : 0.15)
        }
        Rectangle {
            anchors.fill: parent
            radius: 9
            color: "white"
        }
    }
}
