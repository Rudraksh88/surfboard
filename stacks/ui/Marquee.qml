import QtQuick
import "surfaces"
import "Marks.js" as Marks

// The marquee: a rectangle dragged from the Grid's empty space marks the items
// it touches (Marks.js; "rubber band" already names the scroll's overscroll).
// The Grid places this item over the visible rows, which clip it, and feeds it
// the pointer in its own coordinates. The rectangle lives in the rows'
// coordinates (the GridScroll body's), so it stays on the items while they
// scroll: dragged near or past the top or bottom edge it scrolls them
// (Marks.autoscroll) and grows over the rows it uncovers.
Item {
    id: marquee
    required property GridScroll scroll
    // Press point and pointer in the rows' coordinates, and the modifiers held
    // at the press.
    property point start
    property point pointer
    property var modifiers: ({ ctrl: false, shift: false })
    property bool pressed: false
    property bool dragging: false
    // Autoscroll speed (px/s) and whether this drag has scrolled yet.
    property real speed: 0
    property bool scrolled: false
    // The rectangle in the rows' coordinates: { left, top, right, bottom }.
    readonly property var band: ({
        left: Math.min(start.x, end.x), top: Math.min(start.y, end.y),
        right: Math.max(start.x, end.x), bottom: Math.max(start.y, end.y)
    })
    // The pointer held to the visible rows: dragged past an edge, the
    // rectangle stops there and autoscroll extends it.
    readonly property point end: Qt.point(Math.max(0, Math.min(width, pointer.x)),
                                          Math.max(0, Math.min(height, pointer.y)) + scroll.contentY)
    readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
    function snap(v) { return Math.round(v * dpr) / dpr; }
    signal started(var modifiers)
    signal moved(var band)
    signal finished()
    clip: true

    function begin(x, y, modifiers) {
        fade.stop();
        box.opacity = 0;
        start = Qt.point(Math.max(0, Math.min(width, x)), Math.max(0, Math.min(height, y)) + scroll.contentY);
        pointer = Qt.point(x, y);
        marquee.modifiers = modifiers;
        pressed = true;
        dragging = false;
        speed = 0;
        scrolled = false;
    }
    function drag(x, y) {
        if (!pressed) return;
        pointer = Qt.point(x, y);
        if (!dragging) {
            if (Math.abs(end.x - start.x) + Math.abs(end.y - start.y) < Qt.styleHints.startDragDistance) return;
            dragging = true;
            started(modifiers);
        }
        moved(band);
    }
    function finish() {
        const was = dragging;
        pressed = false;
        dragging = false;
        speed = 0;
        if (was) finished();
    }
    // Scrolled under the marquee, by autoscroll or the wheel: it reaches the
    // rows now under the pointer.
    Connections {
        target: marquee.scroll
        function onContentYChanged() { if (marquee.dragging) marquee.moved(marquee.band); }
    }
    FrameAnimation {
        running: marquee.dragging
        onTriggered: {
            const dt = Math.min(frameTime, 0.05);
            marquee.speed = Marks.autoscroll(marquee.speed, marquee.pointer.y, 0, marquee.height,
                                             marquee.pointer.y + marquee.scroll.contentY - marquee.start.y,
                                             !marquee.scrolled, dt);
            if (!marquee.speed) return;
            const bounds = marquee.scroll.bounds;
            const y = marquee.snap(Math.max(bounds.lo, Math.min(bounds.hi, marquee.scroll.contentY + marquee.speed * dt)));
            if (y === marquee.scroll.contentY) return;
            marquee.scrolled = true;
            marquee.scroll.scrollTo(y);
        }
    }
    // Shown while dragged; released, it fades out where it was. A new press
    // during the fade ends it.
    onDraggingChanged: {
        fade.stop();
        if (dragging) box.opacity = 1;
        else fade.start();
    }
    NumberAnimation {
        id: fade
        target: box; property: "opacity"; to: 0
        duration: GridStyle.marqueeFadeMs; easing.type: Easing.OutCubic
    }
    Rectangle {
        id: box
        objectName: "stackGridMarqueeBox"
        readonly property color tint: GridStyle.selectionColor
        opacity: 0
        visible: opacity > 0
        x: marquee.snap(marquee.band.left)
        y: marquee.snap(marquee.band.top - marquee.scroll.contentY)
        width: marquee.snap(marquee.band.right) - x
        height: marquee.snap(marquee.band.bottom - marquee.scroll.contentY) - y
        radius: GridStyle.marqueeRadius
        color: Qt.rgba(tint.r, tint.g, tint.b, GridStyle.marqueeFillOpacity)
        border.color: Qt.rgba(tint.r, tint.g, tint.b, GridStyle.marqueeBorderOpacity)
        border.width: Math.max(1, Math.round(marquee.dpr)) / marquee.dpr
    }
}
