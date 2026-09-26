import QtQuick

// The iOS indeterminate spinner: spokes around a circle, each dimmer than the
// one ahead of it, stepped round rather than swept. The discrete tick is what
// makes it read as that spinner and not as a generic rotating ring — a smooth
// sweep of the same artwork looks like a loading throbber from a decade ago.
Item {
    id: root

    property real size: 16
    property color color: "white"
    property int spokes: 8
    property bool running: true

    // One full turn a second, which is what the platform one does.
    property int cycle: 900

    width: size
    height: size

    Repeater {
        model: root.spokes

        Rectangle {
            required property int index

            width: Math.max(1, root.size * 0.115)
            height: root.size * 0.3
            radius: width / 2
            color: root.color
            // The leading spoke is solid and the trail falls away behind it.
            opacity: 0.16 + 0.84 * (index / (root.spokes - 1))

            x: (root.size - width) / 2
            y: 0
            transform: Rotation {
                origin.x: width / 2
                origin.y: root.size / 2
                angle: index * (360 / root.spokes)
            }
        }
    }

    Timer {
        running: root.running && root.visible
        interval: Math.max(16, root.cycle / root.spokes)
        repeat: true
        onTriggered: root.rotation = (root.rotation + 360 / root.spokes) % 360
    }
}
