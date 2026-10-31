// requestAnimationFrame for the dock: `after(n, fn)` runs fn on the n-th frame
// from now (1 = the next frame), on the surface's vsync-driven clock. Frames
// stop while the surface is not presented; callers that must not wait keep a
// timer or the host's own fallback.
import QtQuick

Item {
    id: queue
    property var pending: []

    function after(count, fn) {
        pending.push({ left: Math.max(1, count), fn: fn });
        if (!frames.running) frames.start();
    }

    FrameAnimation {
        id: frames
        onTriggered: queue.tick()
    }

    function tick() {
        const due = [];
        const keep = [];
        for (const item of pending) {
            if (--item.left <= 0) due.push(item.fn);
            else keep.push(item);
        }
        pending = keep;
        if (keep.length === 0) frames.stop();
        for (const fn of due) fn();
    }
}
