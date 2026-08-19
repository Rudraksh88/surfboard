import QtQuick
import QtQuick.Effects

Rectangle {
    id: button

    property string text: ""
    property bool primary: false
    property bool compact: false
    property bool blocked: false
    property bool waiting: false
    property bool showFocusRing: false
    property color accent: "#0876d6"
    property real focusRingWidth: 4
    property real focusRingAlpha: 0.45
    property real focusRingGap: 0
    readonly property bool hasActiveFocus: activeFocus
    readonly property bool navEnabled: visible && !blocked

    signal activated()
    signal navigate(int delta)

    function takeFocus() { forceActiveFocus() }

    implicitWidth: label.implicitWidth + (compact ? 24 : 32)
    implicitHeight: compact ? 30 : 34
    radius: 50
    color: "transparent"
    opacity: blocked && !waiting ? 0.45 : 1
    Behavior on opacity { NumberAnimation { duration: 140 } }
    activeFocusOnTab: true
    z: activeFocus ? 1 : 0

    Keys.onSpacePressed: if (!blocked) activated()
    Keys.onReturnPressed: if (!blocked) activated()
    Keys.onEnterPressed: if (!blocked) activated()
    Keys.onPressed: (event) => {
        switch (event.key) {
        case Qt.Key_Tab:
        case Qt.Key_Down:
        case Qt.Key_Right:
            button.navigate(1)
            event.accepted = true
            break
        case Qt.Key_Backtab:
        case Qt.Key_Up:
        case Qt.Key_Left:
            button.navigate(-1)
            event.accepted = true
            break
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: parent.radius
        readonly property bool hovered:
            pillHover.hovered && !button.blocked && !button.waiting
        color: button.primary
            ? (hovered ? Qt.lighter(button.accent, 1.25) : button.accent)
            : "#08FFFFFF"
        opacity: button.primary ? 1 : (hovered ? 0.25 : 0.15)
        Behavior on color { ColorAnimation { duration: 90 } }
        Behavior on opacity { NumberAnimation { duration: 90 } }

        layer.enabled: visible && !button.primary
        layer.effect: MultiEffect {
            brightness: 10
            contrast: 6
            saturation: 1.0
        }
    }

    Text {
        id: label
        anchors.centerIn: parent
        width: Math.min(implicitWidth, parent.width - 12)
        elide: Text.ElideRight
        horizontalAlignment: Text.AlignHCenter
        text: button.text
        font.family: "Inter Variable"
        font.weight: Font.DemiBold
        font.variableAxes: ({ "wght": Font.DemiBold })
        font.features: ({ "cpsp": 1, "ss04": 1, "cv03": 1, "cv04": 1 })
        opacity: button.waiting ? 0 : 1
        color: button.primary ? "white" : Qt.rgba(1, 1, 1, 0.92)
        font.pixelSize: button.compact ? 13 : 15
        font.letterSpacing: -0.2
        Behavior on opacity { NumberAnimation { duration: 140 } }
    }

    FocusRing {
        ringWidth: button.focusRingWidth
        gap: button.focusRingGap
        ringColor: Qt.rgba(button.accent.r, button.accent.g, button.accent.b,
                           button.focusRingAlpha)
        active: button.showFocusRing && button.activeFocus && !button.blocked
    }

    Spinner {
        anchors.centerIn: parent
        size: 17
        running: button.waiting
        opacity: button.waiting ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 140 } }
    }

    HoverHandler {
        id: pillHover
        enabled: !button.blocked && !button.waiting
    }
    TapHandler {
        enabled: !button.blocked && !button.waiting
        onTapped: button.activated()
    }
}
