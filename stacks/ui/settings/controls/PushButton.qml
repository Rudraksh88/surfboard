import QtQuick
import ".."

// The macOS push button (FilesSection.svelte .push-button): 24 px, 14 px
// padding (Advanced's: 8), the pop-up button's fill and shadows; hover and
// press lighten it over 200 ms. Narrower than its label (Advanced's grid
// cells), the label ellipsizes. A Tab stop; Space or Return clicks it.
Item {
    id: button

    property string text
    property real padding: 14
    signal clicked()

    // WebKit sizes the button from the label in its 1/64 px layout units
    implicitWidth: padding + Math.ceil(label.implicitWidth * 64) / 64 + padding
    implicitHeight: 24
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
        color: area.pressed ? Qt.rgba(1, 1, 1, 0.17) : area.containsMouse ? Qt.rgba(1, 1, 1, 0.13) : Style.controlBg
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
        anchors.centerIn: parent
        width: Math.min(Math.ceil(implicitWidth * 64) / 64, Math.max(0, button.width - 2 * button.padding))
        text: button.text
        font.pixelSize: 12
        font.weight: Style.labelWeight
    }

    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        onPressed: button.forceActiveFocus()
        onClicked: button.clicked()
    }
}
