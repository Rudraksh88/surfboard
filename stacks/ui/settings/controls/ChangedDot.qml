import QtQuick
import ".."

// The blue "changed from the baseline" dot, faded in over 150 ms and out over
// 200 ms. When its row knows the baseline it is also the per-setting restore:
// hovering shows "old → new", a click sends the baseline value back.
Item {
    id: dot

    property bool changed: false
    property bool restorable: false
    property var from
    property var to
    property var format: value => String(value)
    signal restore(var value)

    readonly property string detail: from !== undefined && to !== undefined
        ? format(from) + " → " + format(to) + (restorable ? " — click restores" : "")
        : "Changed from baseline"

    // Made as it appears: it fades in from 0 when a change made it, and is
    // there at once when its page or row was just made (the page drew it
    // without a transition on mount).
    property bool fadeIn: true
    property bool shown: !fadeIn
    Component.onCompleted: shown = true

    implicitWidth: 6
    implicitHeight: 6
    opacity: shown && changed ? 1 : 0
    visible: opacity > 0
    // timed by where it goes: a duration bound to `changed` could update
    // after the fade had started
    Behavior on opacity {
        id: fade
        NumberAnimation { duration: fade.targetValue > 0 ? 150 : 200 }
    }

    BoxShadow {
        box: Qt.rect(0, 0, 6, 6)
        radius: 3
        blur: 7
        color: Qt.rgba(90 / 255, 200 / 255, 250 / 255, 0.45)
    }
    Rectangle {
        anchors.fill: parent
        radius: 3
        color: Style.changed
    }
    // a wider target than the dot, as the page's ::after inset -7px
    MouseArea {
        anchors.fill: parent
        anchors.margins: -7
        enabled: dot.changed
        acceptedButtons: dot.restorable ? Qt.LeftButton : Qt.NoButton
        onClicked: dot.restore(dot.from)
        Tip {
            text: dot.detail
            above: true
        }
    }
}
