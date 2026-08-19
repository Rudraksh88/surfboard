import QtQuick

Rectangle {
    id: field

    property alias text: input.text
    property string placeholder: ""
    property color accent: "#0876d6"
    property bool busy: false
    property bool errorActive: false
    property string focusRingMode: "auto"
    property real focusRingWidth: 4
    property real focusRingAlpha: 0.45
    property real focusRingGap: 0
    readonly property bool hasActiveFocus: input.activeFocus
    readonly property bool navEnabled: visible
    readonly property bool ringVisible:
        focusRingMode !== "never" && input.activeFocus && !busy

    signal accepted()
    signal edited(string text)
    signal navigate(int delta)

    function takeFocus(selectContents) {
        input.forceActiveFocus()
        if (selectContents)
            input.selectAll()
    }

    function reject() {
        shakeAnimation.restart()
    }

    implicitHeight: 36
    radius: 9
    color: Qt.rgba(0, 0, 0, 0.28)
    opacity: busy ? 0.45 : 1
    Behavior on opacity { NumberAnimation { duration: 140 } }
    border.width: ringVisible ? 0 : 1
    border.color: Qt.rgba(1, 1, 1, 0.09)
    antialiasing: true

    transform: Translate { id: shakeShift }
    SequentialAnimation {
        id: shakeAnimation
        NumberAnimation { target: shakeShift; property: "x"; to: 9; duration: 50; easing.type: Easing.OutQuad }
        NumberAnimation { target: shakeShift; property: "x"; to: -8; duration: 60; easing.type: Easing.InOutQuad }
        NumberAnimation { target: shakeShift; property: "x"; to: 5; duration: 55; easing.type: Easing.InOutQuad }
        NumberAnimation { target: shakeShift; property: "x"; to: -3; duration: 50; easing.type: Easing.InOutQuad }
        NumberAnimation { target: shakeShift; property: "x"; to: 0; duration: 45; easing.type: Easing.OutQuad }
    }

    FocusRing {
        ringWidth: field.focusRingWidth
        gap: field.focusRingGap
        ringColor: field.errorActive
            ? Qt.rgba(1, 0.2706, 0.2275, 0.8)
            : Qt.rgba(field.accent.r, field.accent.g, field.accent.b,
                      field.focusRingAlpha)
        active: field.ringVisible || field.errorActive
    }

    TextInput {
        id: input

        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        verticalAlignment: TextInput.AlignVCenter
        clip: true
        activeFocusOnTab: true
        selectByMouse: true
        readOnly: field.busy
        color: "#f2ffffff"
        selectionColor: field.accent
        selectedTextColor: "white"
        font.family: "Inter Variable"
        font.weight: Font.Medium
        font.variableAxes: ({ "wght": Font.Medium })
        font.pixelSize: 15
        font.letterSpacing: -0.2

        onAccepted: field.accepted()
        onTextEdited: field.edited(text)

        HoverHandler {
            cursorShape: field.busy ? Qt.ArrowCursor : Qt.IBeamCursor
        }

        Keys.onPressed: (event) => {
            if (event.key === Qt.Key_Tab) {
                field.navigate(1)
                event.accepted = true
            } else if (event.key === Qt.Key_Backtab) {
                field.navigate(-1)
                event.accepted = true
            }
        }

        Text {
            anchors.fill: parent
            verticalAlignment: Text.AlignVCenter
            visible: !input.text && !input.preeditText
            text: field.placeholder
            color: Qt.rgba(1, 1, 1, 0.32)
            font.family: "Inter Variable"
            font.pixelSize: 15
            font.weight: Font.Medium
            font.variableAxes: ({ "wght": Font.Medium })
            font.letterSpacing: -0.2
        }
    }
}
