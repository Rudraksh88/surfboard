import QtQuick
import "ScrollMotion.js" as ScrollMotion

// A Flickable scrolled by the wheel and the touchpad after macOS
// (ScrollMotion.js): the touchpad moves the content with the fingers,
// accelerated, drawn frame by frame between the events' own times, and
// throws it on with momentum that further flicks add to; a wheel notch eases a
// few lines; both stretch a rubber band past either end that springs back.
// The Flickable itself takes no input. Part of the native module so the
// stacks (the Grid) and Settings, separate Quickshell shells, share it.
//
// Set contentY directly (keys, a scrollbar drag, Flickable's own fixups) and
// any motion stops there; scrollTo() does the same, glideTo() eases.
// QT_LOGGING_RULES=surfboard.scroll.info=true logs each touchpad release.
Flickable {
    id: flick
    interactive: false

    // The scroll range in content px.
    readonly property var bounds: ({ lo: 0, hi: Math.max(0, contentHeight - height) })
    // False leaves Ctrl+wheel alone.
    property bool controlScrolls: true
    // Whether the motion runs on the frame clock (read-only).
    property bool moving: false
    // The window's ratio, not the output's integer one.
    readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio

    property var motion: ScrollMotion.create(0)
    // The position the motion last put up; anything else came from outside.
    property real shown: 0

    // A programmatic scroll: stops any motion.
    function scrollTo(y) {
        ScrollMotion.jump(motion, y);
        moving = false;
        put(y);
    }
    // Ease to `y` (clamped to the range) as a wheel notch does.
    function glideTo(y) {
        ScrollMotion.glide(motion, y, bounds, clock.now());
        moving = ScrollMotion.moving(motion);
    }
    // Stop any motion where it is, inside the range.
    function stop() {
        if (moving) scrollTo(Math.max(bounds.lo, Math.min(bounds.hi, contentY)));
    }
    // Where a glide is heading; otherwise the position.
    function goal() {
        return ScrollMotion.goal(motion);
    }

    function put(y) {
        shown = y;
        contentY = y;
    }
    // At rest on the device grid, so text and previews stay crisp; exactly at
    // an end, where rounding would cross it.
    function rest(y) {
        if (y <= bounds.lo || y >= bounds.hi) return y;
        return Math.max(bounds.lo, Math.min(bounds.hi, Math.round(y * dpr) / dpr));
    }
    function show() {
        if (!ScrollMotion.moving(motion)) {
            if (motion.mode === "idle") ScrollMotion.jump(motion, rest(motion.y));
            moving = false;
        }
        put(motion.y);
    }

    onContentYChanged: {
        if (Math.abs(contentY - shown) < 1e-6) return;
        ScrollMotion.jump(motion, contentY);
        moving = false;
        shown = contentY;
    }

    WheelClock { id: clock }
    LoggingCategory {
        id: scrollLog
        name: "surfboard.scroll"
        defaultLogLevel: LoggingCategory.Warning
    }
    WheelHandler {
        target: null
        // Not just mice (the default): on KWin, Qt Wayland labels every wheel
        // event, a mouse wheel's too, with the seat's only registered device,
        // a touchpad, and marks touchpad scrolling as system-synthesized.
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => {
            // A touchpad's release still counts, so no gesture is left open.
            if (!flick.controlScrolls && (event.modifiers & Qt.ControlModifier) && event.phase !== Qt.ScrollEnd) return;
            ScrollMotion.wheel(flick.motion, { phase: event.phase, pixel: event.pixelDelta.y,
                                               angle: event.angleDelta.y, lines: Qt.styleHints.wheelScrollLines },
                               flick.bounds, clock.time, clock.now());
            // Frames move the content; a jump shows at once.
            flick.moving = ScrollMotion.moving(flick.motion);
            if (!flick.moving) flick.show();
        }
    }
    FrameAnimation {
        running: flick.moving
        onTriggered: {
            ScrollMotion.frame(flick.motion, flick.bounds, clock.now());
            const thrown = flick.motion.thrown;
            if (thrown) {
                console.info(scrollLog, "touchpad release: fingers at", Math.round(thrown.lift), "px/s, lift after",
                             Math.round(thrown.gap * 1000), "ms, momentum carried", Math.round(thrown.carry),
                             "px/s, thrown at", Math.round(thrown.v), "px/s");
                flick.motion.thrown = null;
            }
            flick.show();
        }
    }
}
