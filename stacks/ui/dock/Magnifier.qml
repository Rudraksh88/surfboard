// Magnification (docs/qml-dock-parity.md sections 4, 5, 21a): App.svelte's
// envelope, per-icon shape smoothing and spread on one frame clock, streaming
// the plate, input and tooltip as applyHoverForTiles does. Time is the frame
// animation's (vsync-driven), so a ramp lands in the same wall time at 60 and
// 120 Hz and every frame advances by the presentation interval.
import QtQuick
import Quickshell
import "lib/zoom-envelope.mjs" as Envelope

Item {
    id: mag
    required property var dock

    // App.svelte:944-953.
    readonly property real zoomInMs: 200
    readonly property real zoomOutMs: 200
    readonly property real cursorSmoothMs: 62
    readonly property real plateLeadMs: 16

    // Envelope (App.svelte zoomAmount / zoomTarget / zoomFrom / zoomStart).
    property real zoomAmount: 0
    property real zoomTarget: 0
    property real zoomFrom: 0
    // 0: stamp on the next frame, which then shows the pose it started from.
    property real zoomStart: 0
    property real cursorX: 0
    property bool hoverInside: false
    property bool hoverActive: false
    // What the host last said (seedPointer / pointerLeft); it vetoes surface
    // motion only once it has spoken (App.svelte:2302).
    property bool hostPointerInside: false
    property bool hostCrossingsSeen: false

    property var renderShape: []
    property real lastShapeAt: 0
    property bool shapesSettling: false

    // The pose the tiles render: empty scales = rest.
    property var scales: []
    property var tx: []
    readonly property bool magnifying: scales.length > 0
    // The pose is held (cursor parked, envelope and shapes at rest): tiles swap
    // in exact device rasters on the device grid until the next move.
    property bool settled: false

    // Frame clock in ms. Across a stop it advances by the wall time that passed,
    // so the first frame after a parked cursor smooths over the same capped gap
    // (min 64 ms) as the page's performance.now() does.
    property real clock: 0
    property real clockBase: 0
    property real stoppedAt: 0
    property bool dirty: false

    // SURFBOARD_DOCK_FRAME_STATS=1: per hover, the frame clock's intervals
    // ("[dock-frames]" in the journal), comparable with the page's rAF numbers
    // in docs/high-refresh-rendering.md.
    readonly property bool frameStats: Quickshell.env("SURFBOARD_DOCK_FRAME_STATS") === "1"
    property var intervals: []
    property real lastFrameAt: 0
    function reportFrames() {
        if (!frameStats || intervals.length < 10) {
            intervals = [];
            return;
        }
        const sorted = intervals.slice().sort((a, b) => a - b);
        const at = q => sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))];
        const span = intervals.reduce((a, v) => a + v, 0);
        const p50 = at(0.5);
        const late = intervals.filter(v => v > 1.5 * p50).length;
        console.log(`[dock-frames] frames=${intervals.length + 1} fps=${(1000 * intervals.length / span).toFixed(1)} `
            + `p50=${p50.toFixed(2)}ms p95=${at(0.95).toFixed(2)}ms max=${sorted[sorted.length - 1].toFixed(2)}ms `
            + `late(>1.5x p50)=${late} (${(100 * late / intervals.length).toFixed(1)}%)`);
        intervals = [];
    }

    function zoomAmountAt(at) {
        if (zoomAmount === zoomTarget) return zoomTarget;
        const rising = zoomTarget > zoomFrom;
        const duration = rising ? zoomInMs : zoomOutMs;
        if (duration <= 0) return zoomTarget;
        const t = Math.min(1, Math.max(0, (at - zoomStart) / duration));
        const ease = 1 - (1 - t) * (1 - t);   // easeOutQuad, both directions
        return zoomFrom + (zoomTarget - zoomFrom) * ease;
    }

    function seedCursor(x) {
        cursorX = x;
        lastShapeAt = 0;
        renderShape = [];
    }

    function setZoomTarget(target) {
        if (zoomTarget === target) return;
        if (target === 1 && zoomAmount === 0) seedCursor(cursorX);
        zoomFrom = zoomAmount;
        // Ramps start on the frame clock: opening from rest always (the first
        // presented frame is rest), any ramp while the clock is stopped.
        zoomStart = (target === 1 && zoomAmount === 0) || !frames.running ? 0 : clock;
        zoomTarget = target;
        if (target === 0) watchdog.restart();
        else watchdog.stop();
        schedule();
    }

    function advanceZoom() {
        if (zoomAmount === zoomTarget) return;
        if (zoomStart === 0) {
            zoomStart = clock;
            return;
        }
        zoomAmount = zoomAmountAt(clock);
    }

    function advanceShapes(target) {
        if (renderShape.length !== target.length) {
            renderShape = target.slice();
            return false;
        }
        const dt = lastShapeAt ? Math.min(64, clock - lastShapeAt) : 0;
        lastShapeAt = clock;
        if (cursorSmoothMs <= 0 || dt <= 0) {
            renderShape = target.slice();
            return false;
        }
        const alpha = 1 - Math.exp(-dt / cursorSmoothMs);
        let moving = false;
        const next = renderShape.slice();
        for (let i = 0; i < target.length; i++) {
            const value = next[i] + (target[i] - next[i]) * alpha;
            next[i] = Math.abs(target[i] - value) < 0.001 ? target[i] : value;
            if (next[i] !== target[i]) moving = true;
        }
        renderShape = next;
        return moving;
    }

    function cancelZoomRamp() {
        zoomAmount = 0;
        zoomTarget = 0;
        zoomFrom = 0;
        zoomStart = 0;
        watchdog.stop();
    }

    // --- pointer (App.svelte magnify / resetZoom / host seed and leave) ------
    function magnify(x) {
        if (!dock.startupSent) return;
        if (dock.zoomFrozen()) return;   // a drag or an external drop owns the row
        if (hostCrossingsSeen && !hostPointerInside) return;
        cursorX = x;
        hoverInside = true;
        if (!hoverActive) {
            if (!hoverIntent.running) hoverIntent.restart();
            return;
        }
        setZoomTarget(1);
        schedule();
    }
    function hostSeed(x, y) {
        hostPointerInside = true;
        hostCrossingsSeen = true;
        magnify(x);
    }
    function hostLeft() {
        hostPointerInside = false;
        hostCrossingsSeen = true;
        resetZoom();
    }
    // The surface's own leave: a fallback while the host says inside.
    function surfaceLeft() {
        if (!hostPointerInside) resetZoom();
    }
    function resetZoom() {
        hoverIntent.stop();
        hoverInside = false;
        dock.setTooltip(-1, 0);
        dock.hoverLost();
        if (!hoverActive || zoomAmount === 0 || zoomOutMs <= 0) {
            resetZoomState();
            return;
        }
        setZoomTarget(0);
    }
    function stopZoomActivity() {
        hoverIntent.stop();
        hoverInside = false;
        hoverActive = false;
        frames.stop();
        dirty = false;
        dock.setTooltip(-1, 0);
        dock.hoverLost();
    }
    function resetZoomState() {
        reportFrames();
        settled = false;
        stopZoomActivity();
        scales = [];
        tx = [];
        cancelZoomRamp();
        dock.publish();
    }
    // A drag or an external drop takes the row: rest pose in one frame (the
    // icons snap to rest size, their positions ease back), no tooltip. A drag
    // also drops the hover; an external drag keeps it for after.
    function freeze(keepHover) {
        if (!keepHover) {
            hoverIntent.stop();
            hoverInside = false;
            hoverActive = false;
        }
        frames.stop();
        dirty = false;
        settled = false;
        dock.setTooltip(-1, 0);
        scales = [];
        tx = [];
        cancelZoomRamp();
    }
    // After a release or a drop: the cursor is known, but the zoom waits for
    // the next real move (App.svelte onWinPointerUp / onExtDrop).
    function seedAfterDrag(x) {
        freeze(false);
        seedCursor(x);
        hoverInside = true;
    }
    // A drop's pins landed: ease the zoom back in under the cursor.
    function dropLanded(x) {
        seedCursor(x);
        hoverInside = true;
        hoverActive = true;
        setZoomTarget(1);
        schedule();
    }

    Timer {
        id: hoverIntent
        interval: Math.max(0, mag.dock.behaviorSettings.hover_delay_ms || 0)
        onTriggered: {
            if (!mag.dock.startupSent || !mag.hoverInside || mag.dock.zoomFrozen() || mag.dock.displayTiles.length === 0) return;
            mag.hoverActive = true;
            mag.setZoomTarget(1);
            mag.schedule();
        }
    }
    // Frames stop while the surface is not presented; timers do not.
    Timer {
        id: watchdog
        interval: mag.zoomOutMs + 250
        onTriggered: if (mag.zoomTarget === 0 && mag.zoomAmount !== 0 && !mag.hoverInside) mag.resetZoomState()
    }

    // --- frame loop (App.svelte recompute) ----------------------------------
    function schedule() {
        dirty = true;
        settled = false;
        if (!frames.running) {
            clockBase = clock + (stoppedAt > 0 ? Math.max(0, Date.now() - stoppedAt) : 0);
            lastFrameAt = 0;
            frames.start();
        }
    }
    FrameAnimation {
        id: frames
        onTriggered: mag.frame()
        onRunningChanged: if (!running) mag.stoppedAt = Date.now()
    }
    function frame() {
        clock = clockBase + frames.elapsedTime * 1000;
        if (frameStats) {
            // Within one run of the clock only: a restart is not a late frame.
            if (lastFrameAt > 0 && clock > lastFrameAt) intervals.push(clock - lastFrameAt);
            if (lastFrameAt > 0 && clock - lastFrameAt > 50)
                console.log(`[dock-frames] long ${(clock - lastFrameAt).toFixed(1)}ms at frame ${intervals.length} zoom=${zoomAmount.toFixed(3)} target=${zoomTarget} inside=${hoverInside} cursor=${cursorX.toFixed(0)}`);
            lastFrameAt = clock;
        }
        dirty = false;
        if (!dock.startupSent) {
            frames.stop();
            return;
        }
        if (dock.zoomFrozen()) {
            freeze(true);
            return;
        }
        advanceZoom();
        applyHover();
        if (zoomAmount === zoomTarget && zoomTarget === 0 && !hoverInside) {
            resetZoomState();
        } else if (!(zoomAmount !== zoomTarget || shapesSettling || dirty)) {
            frames.stop();   // settled: the next move schedules again
            settled = zoomTarget === 1 && magnifying;
        }
    }

    function applyHover() {
        const g = dock.layoutGeometry;
        const tiles = dock.displayTiles;
        const n = tiles.length;
        const centre = dock.panelWidth / 2;
        if (n === 0) {
            scales = [];
            tx = [];
            dock.hoverFrame({}, -1);
            dock.setTooltip(-1, 0);
            dock.sendPlate(2 * g.padX, magnifying);
            dock.sendInput(2 * g.padX, dock.inputHeight);
            return;
        }
        const bw = dock.widths;
        const rest = dock.rowTotal;
        const restCentres = [];
        let x = -rest / 2;
        for (let i = 0; i < n; i++) {
            restCentres.push(x + bw[i] / 2);
            x += bw[i] + g.tileGap;
        }
        const target = tiles.map((tile, i) => tile.kind === "separator" ? 0
            : Envelope.cellZoomFalloff(cursorX - (centre + restCentres[i]), g.falloffRadius, g.base + g.tileGap));
        shapesSettling = advanceShapes(target);
        const s = renderShape.map(shape => 1 + g.zoomBump * zoomAmount * shape);
        const widths = s.map((scale, i) => tiles[i].kind === "separator" ? bw[i] : bw[i] * scale);
        const total = widths.reduce((a, v) => a + v, 0) + Math.max(0, n - 1) * g.tileGap;
        const shapeMass = renderShape.reduce((a, v) => a + v, 0);
        const envelope = total + 2 * g.padX;
        const plateAmount = zoomAmount === 0 && zoomTarget === 1
            ? 0 : Math.max(zoomAmount, zoomAmountAt(clock + plateLeadMs));
        const plateEnvelope = Math.max(rest + g.base * g.zoomBump * plateAmount * shapeMass + 2 * g.padX, envelope);
        const dockLeft = centre - (rest + 2 * g.padX) / 2;
        let nearest = -1;
        let nearestDistance = Infinity;
        let nearestX = 0;
        const shifts = [];
        const offsets = {};
        x = -total / 2;
        for (let i = 0; i < n; i++) {
            const visualCentre = centre + x + widths[i] / 2;
            offsets[dock.keyOf(tiles[i])] = visualCentre - centre;
            shifts.push(x + widths[i] / 2 - restCentres[i]);
            if (tiles[i].kind !== "separator") {
                const distance = Math.abs(cursorX - visualCentre);
                if (distance < nearestDistance) {
                    nearest = i;
                    nearestDistance = distance;
                    nearestX = visualCentre - dockLeft;
                }
            }
            x += widths[i] + g.tileGap;
        }
        scales = s;
        tx = shifts;
        dock.hoverFrame(offsets, nearest);
        dock.setTooltip(hoverInside ? nearest : -1, nearestX);
        dock.sendPlate(plateEnvelope, true);
        dock.sendInput(envelope, dock.inputHoverHeight);
    }
}
