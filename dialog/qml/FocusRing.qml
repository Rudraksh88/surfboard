import QtQuick

// The snap animation deliberately free-runs after the ring starts fading out.
// If focus returns during that fade, the same ring simply brightens in place
// instead of jumping out six pixels and replaying its arrival.
Rectangle {
    id: ring

    property bool active: false
    property real ringWidth: 4
    property real gap: 0
    property color ringColor: "white"
    property real snap: 6
    property int snapDuration: 260
    property int fadeInDuration: 110
    property int fadeOutDuration: 110
    property real spread: snap

    anchors.fill: parent
    anchors.margins: -(ringWidth + gap + spread)
    radius: (parent ? parent.radius : 0) + ringWidth + gap + spread
    color: "transparent"
    border.width: ringWidth
    border.color: ringColor
    Behavior on border.color { ColorAnimation { duration: 200 } }
    antialiasing: true

    opacity: 0
    visible: opacity > 0

    function show() {
        fadeOut.stop()
        if (opacity === 0) {
            spread = snap
            snapIn.restart()
        }
        fadeIn.restart()
    }

    onActiveChanged: {
        if (active) {
            show()
        } else {
            fadeIn.stop()
            fadeOut.restart()
        }
    }
    Component.onCompleted: if (active) show()

    NumberAnimation {
        id: snapIn
        target: ring
        property: "spread"
        to: 0
        duration: ring.snapDuration
        easing.type: Easing.OutQuint
    }
    NumberAnimation {
        id: fadeIn
        target: ring
        property: "opacity"
        to: 1
        duration: ring.fadeInDuration
        easing.type: Easing.OutQuad
    }
    NumberAnimation {
        id: fadeOut
        target: ring
        property: "opacity"
        to: 0
        duration: ring.fadeOutDuration
        easing.type: Easing.InQuad
    }
}
