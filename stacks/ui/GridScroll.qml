import QtQuick
import "surfaces"
import "ScrollMotion.js" as ScrollMotion

// The Grid's scrolling body. It spans the whole panel, so rows scroll up under
// the header and down to the bottom edge, where progressive blur and fade
// strips take them (surfaces/ScrollEdges.qml; also while a Grid that fits
// bounces). Wheel and touchpad scrolling bounce at both ends (ScrollMotion.js);
// the Flickable itself takes no input. Cells go in `cells`, laid out from the
// header's lower edge, so contentY 0 still shows the first row just below the
// header.
Flickable {
    id: scroll
    property real headerHeight: 0
    property real bottomPadding: 0
    // Height of the laid-out rows.
    property real rowsHeight: 0
    // The header pill's backdrop, shown by the edges (HeaderBackdrop).
    property HeaderBackdrop glassBackdrop: null
    default property alias cells: body.data
    // The visible height between the header and the bottom padding.
    readonly property real bodyHeight: height - headerHeight - bottomPadding
    // The window's ratio, not the output's integer one (see GridView.dpr).
    readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
    contentHeight: headerHeight + rowsHeight + bottomPadding
    interactive: false
    clip: true

    readonly property var bounds: ({ lo: 0, hi: Math.max(0, contentHeight - height) })
    property var motion: ScrollMotion.create(0)
    property bool moving: false
    function snap(v) { return Math.round(v * dpr) / dpr; }
    // A programmatic scroll: stops any motion.
    function scrollTo(y) {
        ScrollMotion.jump(motion, y);
        moving = false;
        contentY = y;
    }
    function show() {
        if (ScrollMotion.moving(motion)) {
            contentY = motion.y;
        } else {
            // At rest on the device grid, so text and previews stay crisp.
            if (motion.mode === "idle") ScrollMotion.jump(motion, snap(motion.y));
            contentY = motion.y;
            moving = false;
        }
    }

    Item {
        id: body
        y: scroll.headerHeight
        width: scroll.width
        height: scroll.rowsHeight
    }
    WheelHandler {
        target: null
        // Not just mice (the default): on KWin, Qt Wayland labels every wheel
        // event, a mouse wheel's too, with the seat's only registered device,
        // a touchpad, and marks touchpad scrolling as system-synthesized.
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => {
            // Pick up a scroll made outside (keys, a new selection, fixups).
            if (scroll.motion.mode === "idle") ScrollMotion.jump(scroll.motion, scroll.contentY);
            ScrollMotion.wheel(scroll.motion, { phase: event.phase, pixel: event.pixelDelta.y,
                                                angle: event.angleDelta.y, lines: Qt.styleHints.wheelScrollLines },
                               scroll.bounds, Date.now() / 1000);
            scroll.moving = ScrollMotion.moving(scroll.motion);
            scroll.show();
        }
    }
    FrameAnimation {
        running: scroll.moving
        onTriggered: {
            // Clamp a long stall so a hitch cannot fling the content.
            ScrollMotion.step(scroll.motion, Math.min(frameTime, 0.05), scroll.bounds);
            scroll.show();
        }
    }

    // Always on: a Grid that fits still bounces under its edges, and rows
    // between the strips pass through untouched.
    layer.enabled: true
    layer.smooth: true
    layer.effect: ScrollEdges {
        topHeight: scroll.headerHeight + GridStyle.headerEdgeBelow
        // Fades out over the last strip's height of scrolling.
        bottomStrength: Math.max(0, Math.min(1, (scroll.bounds.hi - scroll.contentY) / GridStyle.bottomEdgeHeight))
        glassBackdrop: scroll.glassBackdrop
    }
}
