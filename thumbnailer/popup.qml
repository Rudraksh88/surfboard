// Thumbnail popup scene. Context properties from main.cpp:
//   windowModel  - WindowModel (uuid/title/appIcon/minimized/node/failed rows)
//   host         - Host bridge: activate(uuid), closeWindow(uuid), hovered(bool)
//   maxRowWidth  - px cap for the tile row (tiles shrink uniformly beyond it)
// Thumbnails render into uniform 16:10 tiles (PipeWireSourceItem letterboxes
// via its own aspect handling), so the popup never reflows when first frames
// or stream sizes arrive; the app icon placeholder crossfades out per tile.

import QtQuick
import org.kde.pipewire as PW

Rectangle {
    id: panel

    readonly property real baseTileW: 240
    readonly property real baseTileH: 150
    readonly property real tileGap: 10
    readonly property real pad: 12
    readonly property real titleH: 20
    readonly property int n: repeater.count
    readonly property real naturalRowW: n * baseTileW + Math.max(0, n - 1) * tileGap
    readonly property real shrink: Math.min(1, (maxRowWidth - 2 * pad) / Math.max(1, naturalRowW))
    readonly property real tileW: baseTileW * shrink
    readonly property real tileH: baseTileH * shrink

    width: row.width + 2 * pad
    height: row.height + 2 * pad
    radius: 12
    color: Qt.rgba(0.11, 0.11, 0.12, 0.62)
    border.width: 1
    border.color: Qt.rgba(1, 1, 1, 0.09)

    HoverHandler {
        id: panelHover
        onHoveredChanged: host.hovered(hovered)
    }

    Row {
        id: row
        x: panel.pad
        y: panel.pad
        spacing: panel.tileGap

        Repeater {
            id: repeater
            model: windowModel

            delegate: Column {
                id: tile
                spacing: 4

                required property string uuid
                required property string title
                required property string appIcon
                required property bool minimized
                required property int node
                required property bool failed

                Rectangle {
                    id: thumbBox
                    width: panel.tileW
                    height: panel.tileH
                    radius: 6
                    clip: true
                    color: Qt.rgba(1, 1, 1, 0.05)
                    border.width: tileHover.hovered ? 2 : 1
                    border.color: tileHover.hovered ? Qt.rgba(1, 1, 1, 0.55)
                                                    : Qt.rgba(1, 1, 1, 0.12)
                    opacity: tile.minimized ? 0.55 : 1.0

                    PW.PipeWireSourceItem {
                        id: pwSource
                        anchors.fill: parent
                        anchors.margins: 1
                        visible: tile.node > 0 && !tile.failed
                        nodeId: tile.node > 0 ? tile.node : 0
                        opacity: ready ? 1 : 0
                        Behavior on opacity { NumberAnimation { duration: 160 } }
                    }

                    // app icon placeholder: shown until frames flow (forever, if
                    // the stream failed)
                    Image {
                        anchors.centerIn: parent
                        width: Math.min(64, panel.tileH * 0.45)
                        height: width
                        sourceSize: Qt.size(width, height)
                        source: tile.appIcon ? "image://theme/" + tile.appIcon : ""
                        visible: !pwSource.ready || tile.failed
                        opacity: visible ? 0.8 : 0
                        Behavior on opacity { NumberAnimation { duration: 160 } }
                    }

                    HoverHandler { id: tileHover }

                    TapHandler {
                        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                        onTapped: (eventPoint, button) => {
                            if (button === Qt.MiddleButton)
                                host.closeWindow(tile.uuid);
                            else
                                host.activate(tile.uuid);
                        }
                    }

                    // close button, revealed on tile hover (Windows-taskbar style)
                    Rectangle {
                        anchors.top: parent.top
                        anchors.right: parent.right
                        anchors.margins: 5
                        width: 20
                        height: 20
                        radius: 10
                        color: closeHover.hovered ? Qt.rgba(0.86, 0.21, 0.18, 0.95)
                                                  : Qt.rgba(0, 0, 0, 0.55)
                        visible: tileHover.hovered || closeHover.hovered
                        Text {
                            anchors.centerIn: parent
                            text: "✕"
                            color: "white"
                            font.pixelSize: 11
                        }
                        HoverHandler { id: closeHover }
                        TapHandler {
                            onTapped: host.closeWindow(tile.uuid)
                        }
                    }
                }

                Text {
                    width: panel.tileW
                    height: panel.titleH
                    text: tile.title
                    color: Qt.rgba(1, 1, 1, 0.9)
                    font.pixelSize: 12
                    elide: Text.ElideMiddle
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
    }
}
