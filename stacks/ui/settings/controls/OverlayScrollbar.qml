import QtQuick
import "../lib/scroll-fx.mjs" as Fx
import ".."

// The macOS overlay scrollbar beside the section column
// (OverlayScrollbar.svelte): it shows while scrolling and hides 900 ms after,
// widens under the pointer, and drags.
Item {
    id: bar

    property Flickable flickable
    property bool hovered: false
    property bool dragging: false
    property bool poked: false
    readonly property var metrics: flickable
        ? Fx.scrollbar(flickable.contentY, flickable.contentHeight, flickable.height)
        : ({ scrollable: false, track: 0, thumb: 0, thumbTop: 0 })
    readonly property bool wide: hovered || dragging

    visible: metrics.scrollable
    width: 14
    height: metrics.track
    opacity: poked || hovered || dragging ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: 260; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }

    function poke() {
        poked = true;
        hide.restart();
    }
    Timer {
        id: hide
        interval: 900
        onTriggered: if (!bar.hovered && !bar.dragging) bar.poked = false
    }
    Connections {
        target: bar.flickable
        function onContentYChanged() { bar.poke(); }
    }

    Rectangle {
        id: thumb
        x: bar.width - width
        y: bar.metrics.thumbTop
        width: bar.wide ? 9 : 5
        height: bar.metrics.thumb
        radius: 5
        color: bar.wide ? Qt.rgba(1, 1, 1, 0.36) : Qt.rgba(1, 1, 1, 0.24)
        Behavior on width { NumberAnimation { duration: 160; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
        Behavior on color { ColorAnimation { duration: 160; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
    }

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        preventStealing: true
        property real startY: 0
        property real startTop: 0
        onEntered: bar.hovered = true
        onExited: {
            bar.hovered = false;
            bar.poke();
        }
        onPressed: mouse => {
            // only the thumb drags; the track is just the hover lane
            if (mouse.y < thumb.y || mouse.y > thumb.y + thumb.height) {
                mouse.accepted = false;
                return;
            }
            bar.dragging = true;
            startY = mouse.y;
            startTop = bar.flickable.contentY;
        }
        onPositionChanged: mouse => {
            if (!bar.dragging) return;
            const f = bar.flickable;
            const next = Fx.dragScroll(startTop, mouse.y - startY, f.contentHeight, f.height,
                                       bar.metrics.track, bar.metrics.thumb);
            f.contentY = Math.max(0, Math.min(f.contentHeight - f.height, next));
        }
        onReleased: {
            bar.dragging = false;
            bar.poke();
        }
    }
}
