import QtQuick

Rectangle {
    id: option

    property string value: ""
    property string label: ""
    property string detail: ""
    property bool selected: false
    property bool blocked: false
    property bool showFocusRing: false
    property color accent: "#0876d6"
    property real focusRingWidth: 4
    property real focusRingAlpha: 0.45
    property real focusRingGap: 0
    readonly property bool hasActiveFocus: activeFocus
    readonly property bool navEnabled: visible && !blocked

    signal chosen(string value)
    signal navigate(int delta)

    function takeFocus() { forceActiveFocus() }

    implicitHeight: detail.length > 0 ? 52 : 38
    radius: 10
    color: selected ? Qt.rgba(accent.r, accent.g, accent.b, 0.16) : "#0AFFFFFF"
    border.width: 1
    border.color: selected ? Qt.rgba(accent.r, accent.g, accent.b, 0.72)
                           : "#12FFFFFF"
    opacity: blocked ? 0.45 : 1
    activeFocusOnTab: true
    z: activeFocus ? 1 : 0

    Behavior on color { ColorAnimation { duration: 100 } }
    Behavior on border.color { ColorAnimation { duration: 100 } }
    Behavior on opacity { NumberAnimation { duration: 140 } }

    Keys.onSpacePressed: if (!blocked) chosen(value)
    Keys.onReturnPressed: if (!blocked) chosen(value)
    Keys.onEnterPressed: if (!blocked) chosen(value)
    Keys.onPressed: (event) => {
        switch (event.key) {
        case Qt.Key_Tab:
        case Qt.Key_Down:
        case Qt.Key_Right:
            option.navigate(1)
            event.accepted = true
            break
        case Qt.Key_Backtab:
        case Qt.Key_Up:
        case Qt.Key_Left:
            option.navigate(-1)
            event.accepted = true
            break
        }
    }

    Rectangle {
        id: radio
        width: 16
        height: 16
        radius: 8
        anchors.left: parent.left
        anchors.leftMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        color: "transparent"
        border.width: 1.5
        border.color: option.selected ? option.accent : "#66FFFFFF"

        Rectangle {
            anchors.centerIn: parent
            width: 8
            height: 8
            radius: 4
            color: option.accent
            scale: option.selected ? 1 : 0
            opacity: option.selected ? 1 : 0
            Behavior on scale { NumberAnimation { duration: 120; easing.type: Easing.OutBack } }
            Behavior on opacity { NumberAnimation { duration: 90 } }
        }
    }

    Column {
        anchors.left: radio.right
        anchors.right: parent.right
        anchors.leftMargin: 10
        anchors.rightMargin: 10
        anchors.verticalCenter: parent.verticalCenter
        spacing: 1

        MacWhiteLabel {
            width: parent.width
            text: option.label
            variant: "main"
            font.pixelSize: 13
            elide: Text.ElideRight
        }
        MacWhiteLabel {
            width: parent.width
            visible: text.length > 0
            text: option.detail
            variant: "sub"
            font.pixelSize: 11
            elide: Text.ElideRight
        }
    }

    FocusRing {
        ringWidth: option.focusRingWidth
        gap: option.focusRingGap
        ringColor: Qt.rgba(option.accent.r, option.accent.g, option.accent.b,
                           option.focusRingAlpha)
        active: option.showFocusRing && option.activeFocus && !option.blocked
    }

    HoverHandler {
        enabled: !option.blocked
        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        enabled: !option.blocked
        onTapped: option.chosen(option.value)
    }
}
