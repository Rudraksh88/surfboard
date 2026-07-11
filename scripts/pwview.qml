// Dev viewer for KWin screencast streams: renders a PipeWire node id live.
// Pairs with the thumbnailer's probe mode:
//
//   SDT_HOLD_MS=30000 ./target/debug/svelte-dock-thumbnailer --check-cast '{<uuid>}'
//   # note the printed node id, then (second terminal):
//   QT_FORCE_STDERR_LOGGING=1 qml6 scripts/pwview.qml -- <node>
//
// (QT_FORCE_STDERR_LOGGING because Qt routes console.log to journald when
// stderr is not a tty.)

import QtQuick
import QtQuick.Window
import org.kde.pipewire as PW

Window {
    id: win
    width: 640
    height: 400
    visible: true
    color: "#111"
    title: "pwview — node " + src.nodeId

    PW.PipeWireSourceItem {
        id: src
        anchors.fill: parent
        nodeId: parseInt(Qt.application.arguments[Qt.application.arguments.length - 1], 10)
        onStateChanged: console.log("pwview state:", state)
        onStreamSizeChanged: console.log("pwview streamSize:", streamSize.width, "x", streamSize.height)
    }

    Text {
        anchors.centerIn: parent
        visible: !src.ready
        color: "#888"
        text: "waiting for frames from node " + src.nodeId + "…"
    }
}
