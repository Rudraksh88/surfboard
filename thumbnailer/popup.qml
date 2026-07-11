// Thumbnail popup scene. Context properties from main.cpp:
//   windowModel  - WindowModel (uuid/title/appIcon/minimized/active/serial/node/failed)
//   host         - Host bridge: activate(uuid), closeWindow(uuid), hovered(bool)
//   maxRowWidth  - px cap for the tile row (tiles shrink uniformly beyond it)
// Thumbnails render into uniform 16:10 tiles (PipeWireSourceItem letterboxes
// via its own aspect handling), so the popup never reflows when first frames
// or stream sizes arrive; the app icon placeholder crossfades out per tile.
//
// Size animation note (settled by eye, 2026-07-11): animating the window
// itself resizes the layer surface per frame — compositor-paced, not a full
// 120fps — but the compositor blur region then tracks the panel exactly. A
// transparent-envelope variant (GPU-smooth inner panel, two surface resizes)
// was tried and REJECTED: the blur rectangle lagged the animated panel, which
// reads worse than the slower-but-coherent whole-surface animation.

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

    // While the pointer is inside, never shrink: closing an end tile would
    // pull the surface out from under the pointer -> hover-exit -> the dock's
    // grace timer dismisses the popup (seen live). Growth can't eject the
    // pointer, so it stays immediate; the ratchet releases on pointer exit.
    readonly property real naturalW: row.width + 2 * pad
    property real holdW: 0
    onNaturalWChanged: if (panelHover.hovered && naturalW > holdW) holdW = naturalW

    width: Math.max(naturalW, holdW)
    height: row.height + 2 * pad
    // smooth the ratchet release (and growth) instead of snapping
    Behavior on width { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
    radius: 12
    color: Qt.rgba(0.11, 0.11, 0.12, 0.62)
    border.width: 1
    border.color: Qt.rgba(1, 1, 1, 0.09)

    HoverHandler {
        id: panelHover
        onHoveredChanged: {
            panel.holdW = hovered ? panel.naturalW : 0
            host.hovered(hovered)
        }
    }

    Row {
        id: row
        anchors.horizontalCenter: parent.horizontalCenter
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
                required property bool active
                required property var serial
                required property int node
                required property bool failed

                // hover/click cover the WHOLE tile (thumbnail + title)
                HoverHandler { id: tileHover }

                TapHandler {
                    acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                    onTapped: (eventPoint, button) => {
                        // stacked TapHandlers BOTH fire on one release (Qt
                        // passive grabs): a ✕ click must not also activate
                        if (closeHover.hovered)
                            return;
                        if (button === Qt.MiddleButton)
                            host.closeWindow(tile.uuid);
                        else
                            host.activate(tile.uuid);
                    }
                }

                Rectangle {
                    id: thumbBox
                    width: panel.tileW
                    height: panel.tileH
                    radius: 6
                    clip: true
                    color: Qt.rgba(1, 1, 1, 0.05)
                    // outline: pointer hover wins, then the active window
                    // (tracks scroll-cycling live via spec updates)
                    border.width: tileHover.hovered || tile.active ? 2 : 1
                    border.color: tileHover.hovered ? Qt.rgba(1, 1, 1, 0.55)
                                : tile.active       ? Qt.rgba(1, 1, 1, 0.38)
                                                    : Qt.rgba(1, 1, 1, 0.12)
                    opacity: tile.minimized ? 0.55 : 1.0

                    PW.PipeWireSourceItem {
                        id: pwSource
                        anchors.fill: parent
                        anchors.margins: 1
                        visible: (tile.serial > 0 || tile.node > 0) && !tile.failed
                        // v6 serial is stable across aggressive PipeWire node-id
                        // reuse. Never let the later `created(node)` event replace
                        // an already-bound serial stream; nodeId is pre-v6 fallback.
                        objectSerial: tile.serial > 0 ? tile.serial : 0
                        nodeId: tile.serial > 0 ? 0 : (tile.node > 0 ? tile.node : 0)
                        opacity: ready ? 1 : 0
                        Behavior on opacity { NumberAnimation { duration: 160 } }
                    }

                    // app icon placeholder: shown until frames flow
                    // (forever, if the stream failed)
                    Image {
                        anchors.centerIn: parent
                        width: Math.min(64, panel.tileH * 0.45)
                        height: width
                        sourceSize: Qt.size(width, height)
                        // dock tiles ship data: URIs; bare names resolve via
                        // the theme provider (handy for handcrafted specs)
                        source: !tile.appIcon ? ""
                              : tile.appIcon.startsWith("data:") || tile.appIcon.startsWith("file:")
                                  ? tile.appIcon
                              : tile.appIcon.startsWith("/") ? "file://" + tile.appIcon
                              : "image://theme/" + tile.appIcon
                        visible: !pwSource.ready || tile.failed
                        opacity: visible ? 0.8 : 0
                        Behavior on opacity { NumberAnimation { duration: 160 } }
                    }

                    // close button, revealed on tile hover (Windows style)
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
