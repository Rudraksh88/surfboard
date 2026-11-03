import QtQuick
import "controls"

// The sidebar (SettingsApp.svelte .sidebar): window lights, the wordmark,
// the section list with its changed dots, and the connection line.
Item {
    id: sidebar

    property string selected: "appearance"
    // section id → whether it differs from the baseline
    property var changes: ({})
    property bool connected: false
    // The first snapshot puts its dots up at once, as the page drew them
    // with the window; changes after it fade.
    property bool settled: false
    onConnectedChanged: if (connected) Qt.callLater(() => sidebar.settled = sidebar.connected)
    readonly property alias lights: lights
    signal select(string section)
    signal closeRequested()
    signal minimizeRequested()
    signal zoomRequested()

    readonly property var sections: [
        { id: "appearance", label: "Appearance", icon: "palette" },
        { id: "layout", label: "Layout", icon: "panels-top-left" },
        { id: "behavior", label: "Behavior", icon: "rocket" },
        { id: "previews", label: "Window previews", icon: "gallery-horizontal-end" },
        { id: "files", label: "Files and menus", icon: "menu" },
        { id: "stacks", label: "Stacks", icon: "stacks" },
        { id: "presets", label: "Presets", icon: "bookmark" },
        { id: "advanced", label: "Advanced", icon: "wrench" },
        { id: "updates", label: "Updates", icon: "refresh-cw" },
    ]

    // padding 23 15 18; the right 1 px is the border
    readonly property real inner: width - 30 - 1

    Rectangle {
        anchors.fill: parent
        topLeftRadius: Style.windowRadius
        bottomLeftRadius: Style.windowRadius
        color: Qt.rgba(0, 0, 0, 0.2)
    }
    Rectangle {
        x: sidebar.width - 1
        width: 1
        height: sidebar.height
        color: Qt.rgba(1, 1, 1, 0.07)
    }

    TrafficLights {
        id: lights
        x: 15 + 10
        y: 23
        onClose: sidebar.closeRequested()
        onMinimize: sidebar.minimizeRequested()
        onZoom: sidebar.zoomRequested()
    }

    // The wordmark at the page's size and place: 28.5 device px tall at 1.5,
    // half a px off the grid, so resampled, as WebKit's is (edge contrast
    // measured equal, rig 2026-11-01); snapping it to whole device px only
    // gained 3-6 % at a 2-3 % size change.
    Image {
        x: 15 + 10
        y: 72 + (28 - height) / 2
        height: 19
        width: height * 200 / 22
        source: Qt.resolvedUrl("assets/wordmark.svg")
        sourceSize: Qt.size(width, height)
        smooth: true
    }

    Column {
        x: 15
        y: 130
        width: sidebar.inner
        spacing: 4

        Repeater {
            model: sidebar.sections
            Item {
                id: entry
                required property var modelData
                readonly property bool active: modelData.id === sidebar.selected
                readonly property bool changed: sidebar.changes[modelData.id] === true
                width: parent.width
                height: 32

                Rectangle {
                    anchors.fill: parent
                    radius: 7
                    color: entry.active ? Style.accent : area.containsMouse ? Qt.rgba(1, 1, 1, 0.06) : "transparent"
                }
                Icon {
                    x: 10
                    anchors.verticalCenter: parent.verticalCenter
                    name: entry.modelData.icon
                    size: 16
                    // currentColor at 82 % under an 82 % opacity
                    opacity: entry.active ? 1 : 0.82 * 0.82
                }
                // centred by the grid, not a line-height: no floored leading
                UiText {
                    x: 10 + 19 + 9
                    y: (parent.height - height) / 2
                    width: parent.width - x - 10
                    text: entry.modelData.label
                    color: entry.active ? "white" : Qt.rgba(1, 1, 1, 0.82)
                    font.weight: Font.Medium
                    font.letterSpacing: 0.065
                }
                Item {
                    x: parent.width - 10 - 6
                    y: (parent.height - 6) / 2
                    width: 6
                    height: 6
                    opacity: entry.changed ? 1 : 0
                    visible: opacity > 0
                    Behavior on opacity {
                        id: dotFade
                        enabled: sidebar.settled
                        NumberAnimation { duration: dotFade.targetValue > 0 ? 150 : 200 }
                    }
                    BoxShadow {
                        box: Qt.rect(0, 0, 6, 6)
                        radius: 3
                        blur: 7
                        color: entry.active ? Qt.rgba(1, 1, 1, 0.4) : Qt.rgba(90 / 255, 200 / 255, 250 / 255, 0.48)
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: 3
                        color: entry.active ? "white" : Style.changed
                    }
                }
                MouseArea {
                    id: area
                    anchors.fill: parent
                    hoverEnabled: true
                    onPressed: entry.forceActiveFocus()
                    onClicked: sidebar.select(entry.modelData.id)
                }
            }
        }
    }

    // the quiet macOS status line at the bottom
    Item {
        x: 15 + 12
        y: sidebar.height - 18 - 5 - 13
        height: 13
        width: sidebar.inner - 24
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 7
            height: 7
            radius: 3.5
            color: sidebar.connected ? "#35c759" : Qt.rgba(1, 1, 1, 0.22)
            Behavior on color { ColorAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
        }
        UiText {
            x: 7 + 7
            lineBox: 13
            text: sidebar.connected ? "Dock connected" : "Waiting for dock…"
            color: Style.ink
            font.pixelSize: 11
            font.weight: Font.Medium
        }
    }
}
