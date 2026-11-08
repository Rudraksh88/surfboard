import QtQuick
import "lib/window-frame.mjs" as Frame

// The undecorated window's frame (src/settings_window.rs drag_handle and
// resize_edge): 7 px edges and 13 px corners resize, the header band moves,
// and two header presses inside 400 ms zoom (a system move swallows Qt's own
// double-click count).
Item {
    id: frame

    property var window
    // false while maximized: no resize edges
    property bool resizable: true
    signal resizeStarted()
    signal zoom()

    property real lastPress: 0

    // the header band, less the traffic lights and the scrollbar lane
    MouseArea {
        width: frame.width
        height: 76
        containmentMask: QtObject {
            function contains(point: point): bool {
                return Frame.dragHandle(point.x, point.y, frame.width);
            }
        }
        onPressed: mouse => {
            const now = Date.now();
            if (now - frame.lastPress < Frame.DOUBLE_PRESS_MS) {
                frame.lastPress = 0;
                frame.zoom();
                return;
            }
            frame.lastPress = now;
            frame.window.startSystemMove();
        }
    }

    // the title is a grab handle, as .title-block's cursor said
    property real titleX: 0
    property real titleWidth: 0
    MouseArea {
        x: frame.titleX
        y: 0
        width: frame.titleWidth
        height: 76
        acceptedButtons: Qt.NoButton
        cursorShape: Qt.OpenHandCursor
    }

    Repeater {
        model: [
            { edges: Frame.TOP, cursor: Qt.SizeVerCursor },
            { edges: Frame.BOTTOM, cursor: Qt.SizeVerCursor },
            { edges: Frame.LEFT, cursor: Qt.SizeHorCursor },
            { edges: Frame.RIGHT, cursor: Qt.SizeHorCursor },
            { edges: Frame.TOP | Frame.LEFT, cursor: Qt.SizeFDiagCursor },
            { edges: Frame.TOP | Frame.RIGHT, cursor: Qt.SizeBDiagCursor },
            { edges: Frame.BOTTOM | Frame.LEFT, cursor: Qt.SizeBDiagCursor },
            { edges: Frame.BOTTOM | Frame.RIGHT, cursor: Qt.SizeFDiagCursor },
        ]
        MouseArea {
            id: edge
            required property var modelData
            readonly property int edges: modelData.edges
            readonly property bool corner: (edges & (Frame.TOP | Frame.BOTTOM)) && (edges & (Frame.LEFT | Frame.RIGHT))
            visible: frame.resizable
            // the page's .resize-handles: 7 px strips inset 12 px, 13 px corners
            x: (edges & Frame.RIGHT) ? frame.width - width : 0
            y: (edges & Frame.BOTTOM) ? frame.height - height : 0
            width: corner ? 13 : (edges & (Frame.LEFT | Frame.RIGHT)) ? 7 : frame.width
            height: corner ? 13 : (edges & (Frame.TOP | Frame.BOTTOM)) ? 7 : frame.height
            cursorShape: modelData.cursor
            onPressed: {
                frame.resizeStarted();
                frame.window.startSystemResize(edges);
            }
        }
    }
}
