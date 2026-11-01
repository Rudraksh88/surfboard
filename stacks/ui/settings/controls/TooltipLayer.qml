import QtQuick
import "../lib/overlay-place.mjs" as Place
import ".."

// The one tooltip bubble (settings.css .app-tooltip, Figma node 4331-12271):
// Ultrathick-Dark material, a white 15 % inner stroke, #f5f5f5 label. It fades
// and settles 2 px down over 90 ms when shown and goes at once when hidden.
Item {
    id: layer

    property Item target: null
    property string text
    property bool above: false
    property bool shown: false

    anchors.fill: parent

    function show(item, label, isAbove) {
        target = item;
        text = label;
        above = isAbove;
        shown = false;
        place();
        settle.restart();
    }
    function update(item, label) {
        if (item !== target) return;
        text = label;
        place();
    }
    function hide(item) {
        if (item !== target) return;
        target = null;
        shown = false;
    }
    function place() {
        if (!target) return;
        const r = target.mapToItem(layer, 0, 0, target.width, target.height);
        const at = Place.tooltipPlacement(r, { width: bubble.width, height: bubble.height },
                                          { width: layer.width, height: layer.height }, above);
        bubble.x = at.x;
        bubble.baseY = at.y;
    }

    // the page adds .is-visible on the next frame, so the transition runs
    Timer {
        id: settle
        interval: 0
        onTriggered: layer.shown = layer.target !== null
    }

    TextMetrics {
        id: natural
        font: label.font
        text: layer.text
    }

    Item {
        id: bubble

        property real baseY: 0
        visible: layer.target !== null
        width: Math.min(320, Math.ceil(natural.advanceWidth) + 16)
        height: label.height + 6
        y: baseY + (layer.shown ? 0 : -2)
        opacity: layer.shown ? 1 : 0
        onWidthChanged: layer.place()
        onHeightChanged: layer.place()
        Behavior on opacity { enabled: layer.shown; NumberAnimation { duration: 90; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
        Behavior on y { enabled: layer.shown; NumberAnimation { duration: 90; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }

        BoxShadow {
            box: Qt.rect(0, 0, bubble.width, bubble.height)
            radius: 5
            offsetY: 6
            blur: 18
            color: Qt.rgba(0, 0, 0, 0.38)
        }
        // 0 0 0 0.5px rgba(0, 0, 0, 0.4)
        Rectangle {
            x: -0.5
            y: -0.5
            width: parent.width + 1
            height: parent.height + 1
            radius: 5.5
            color: "transparent"
            border.width: 0.5
            border.color: Qt.rgba(0, 0, 0, 0.4)
        }
        // rgba(30, 30, 30, 0.72) over a 28 px saturating backdrop blur in the
        // page; WebKit's backdrop on the translucent window made it read as
        // rgba(27, 27, 27, 0.88) over what lies beneath (rig A/B, solved from
        // the bubble against its surround). Qt Quick has no backdrop.
        Box {
            anchors.fill: parent
            radius: 5
            color: Qt.rgba(27 / 255, 27 / 255, 27 / 255, 0.88)
            borderWidth: 1
            borderColor: Qt.rgba(1, 1, 1, 0.15)
        }
        UiText {
            id: label
            x: 8
            y: 3
            width: bubble.width - 16
            text: layer.text
            color: "#f5f5f5"
            font.pixelSize: 11
            font.weight: Font.Medium
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineBox: 11 * 1.35
        }
    }
}
