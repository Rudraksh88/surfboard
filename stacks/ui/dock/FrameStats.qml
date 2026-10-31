// SURFBOARD_DOCK_FRAME_STATS=1: the frame intervals of one motion (a hover, a
// slide, the startup springs) as one "[dock-frames] <kind> ..." line in the
// surface's log, comparable with the page's rAF numbers
// (docs/high-refresh-rendering.md).
import QtQuick
import Quickshell

QtObject {
    readonly property bool enabled: Quickshell.env("SURFBOARD_DOCK_FRAME_STATS") === "1"
    property var intervals: []
    property real last: 0

    // A frame at clock time `ms`; the interval since the last one, or 0.
    // Within one run of a clock only: reset() first, a restart is not a late
    // frame.
    function note(ms) {
        if (!enabled) return 0;
        const gap = last > 0 && ms > last ? ms - last : 0;
        if (gap > 0) intervals.push(gap);
        last = ms;
        return gap;
    }
    function count() { return intervals.length; }
    function reset() {
        intervals = [];
        last = 0;
    }
    function report(kind, minimum) {
        if (!enabled || intervals.length < (minimum === undefined ? 10 : minimum)) {
            reset();
            return;
        }
        const sorted = intervals.slice().sort((a, b) => a - b);
        const at = q => sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))];
        const span = intervals.reduce((a, v) => a + v, 0);
        const p50 = at(0.5);
        const late = intervals.filter(v => v > 1.5 * p50).length;
        console.log(`[dock-frames] ${kind} frames=${intervals.length + 1} fps=${(1000 * intervals.length / span).toFixed(1)} `
            + `p50=${p50.toFixed(2)}ms p95=${at(0.95).toFixed(2)}ms max=${sorted[sorted.length - 1].toFixed(2)}ms `
            + `late(>1.5x p50)=${late} (${(100 * late / intervals.length).toFixed(1)}%)`);
        reset();
    }
}
