import QtQuick

// Borderless secondary action: label only, no pill. The padding is still a
// real button-sized target — only the plate is gone, so the icon row reads as
// two links under the field rather than a second pair of buttons competing
// with Cancel/Save.
Rectangle {
    id: button

    property string text: ""
    property bool blocked: false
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

    implicitWidth: label.implicitWidth + 22
    implicitHeight: 28
    radius: 8
    color: "transparent"
    opacity: blocked ? 0.4 : 1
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

    Text {
        id: label
        anchors.centerIn: parent
        text: button.text
        font.family: "Inter Variable"
        font.weight: Font.DemiBold
        font.variableAxes: ({ "wght": Font.DemiBold })
        font.features: ({ "cpsp": 1, "ss04": 1, "cv03": 1, "cv04": 1 })
        font.pixelSize: 13
        font.letterSpacing: -0.2
        color: "white"
        // Hover lifts the label to full strength instead of painting a plate.
        opacity: (textHover.hovered && !button.blocked) || button.activeFocus
                 ? 1 : 0.75
        Behavior on opacity { NumberAnimation { duration: 90 } }
    }

    FocusRing {
        ringWidth: button.focusRingWidth
        gap: button.focusRingGap
        ringColor: Qt.rgba(button.accent.r, button.accent.g, button.accent.b,
                           button.focusRingAlpha)
        active: button.showFocusRing && button.activeFocus && !button.blocked
    }

    HoverHandler {
        id: textHover
        enabled: !button.blocked
        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        enabled: !button.blocked
        onTapped: button.activated()
    }
}
