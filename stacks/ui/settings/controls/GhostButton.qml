import QtQuick
import ".."

// The quiet 28 px icon button in a group's header (.ghost-button): its
// frame and icon light up on hover over 200 ms; disabled it fades to 30 %
// and takes no pointer at all, tooltip included (a disabled Qt item still
// sees hover, so the hover state checks `enabled` itself). A Tab stop; Space
// or Return clicks it.
Item {
    id: ghost

    property string icon: "rotate-ccw"
    property string tip
    signal clicked()

    readonly property bool lit: area.containsMouse && enabled

    implicitWidth: 28
    implicitHeight: 28
    opacity: enabled ? 1 : 0.3
    scale: area.pressed ? 0.94 : 1
    Behavior on scale { NumberAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.easeOut } }
    Behavior on opacity { NumberAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.easeOut } }
    activeFocusOnTab: true
    Keys.onPressed: event => { if (KeyFocus.activation(event, ghost)) ghost.clicked(); }

    FocusRing {
        box: Qt.rect(0, 0, ghost.width, ghost.height)
        radius: 8
        focused: ghost.activeFocus
    }
    Box {
        anchors.fill: parent
        radius: 8
        color: ghost.lit ? Qt.rgba(1, 1, 1, 0.05) : "transparent"
        borderWidth: 1
        borderColor: ghost.lit ? Qt.rgba(1, 1, 1, 0.1) : "transparent"
        Behavior on color { ColorAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.easeOut } }
        Behavior on borderColor { ColorAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.easeOut } }
    }
    Icon {
        anchors.centerIn: parent
        name: ghost.icon
        size: 14
        opacity: ghost.lit ? 0.55 : 0.28
        Behavior on opacity { NumberAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.easeOut } }
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        onPressed: ghost.forceActiveFocus()
        onClicked: ghost.clicked()
        Tip { text: ghost.enabled ? ghost.tip : "" }
    }
}
