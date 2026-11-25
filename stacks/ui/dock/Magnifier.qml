// Magnification (docs/qml-dock-parity.md sections 4, 5, 21a): App.svelte's
// envelope, per-icon shape smoothing and spread on one frame clock, streaming
// the plate, input and tooltip as applyHoverForTiles does. Time is the frame
// animation's (vsync-driven), so a ramp lands in the same wall time at 60 and
// 120 Hz and every frame advances by the presentation interval.
import QtQuick
import "lib/zoom-envelope.mjs" as Envelope
import "lib/zoom-row.mjs" as Row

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
    // The same shapes by tile key, so a tile entering or leaving mid-hover
    // keeps the others' (lib/zoom-row.mjs smoothShapes).
    property var shapeByKey: ({})
    property real lastShapeAt: 0
    property bool shapesSettling: false

    // The pose the tiles render: empty scales = rest. By slot, and by tile
    // key ({scale, shift}), which the tiles read: between a tile entering or
    // leaving and the next frame, the slots have moved but the pose has not.
    property var scales: []
    property var tx: []
    property var poses: ({})
    function zoomOf(key) {
        const pose = poses[key];
        return pose ? pose.scale : 1;
    }
    // A tile with no pose yet (it entered since the last frame) sits where
    // that frame's layout puts it at scale 1, beside a neighbour.
    function shiftOf(key, slot) {
        const pose = poses[key];
        if (pose) return pose.shift;
        if (!magnifying) return 0;
        const tiles = dock.displayTiles;
        const near = index => {
            const tile = tiles[index];
            const other = tile ? poses[dock.keyOf(tile)] : null;
            return other ? { shift: other.shift, width: dock.widths[index], scale: other.scale } : null;
        };
        return Row.entryShift(near(slot - 1), near(slot + 1));
    }
    function clearPose() {
        scales = [];
        tx = [];
        poses = ({});
    }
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

    // SURFBOARD_DOCK_FRAME_STATS=1: per hover, the frame clock's intervals.
    readonly property FrameStats stats: FrameStats {}
    function reportFrames() { stats.report("hover"); }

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
        shapeByKey = ({});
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

    // A new hover (no shapes yet) starts on the targets; mid-hover each
    // tile's shape moves on from its own, a new tile's from 0.
    function advanceShapes(target, keys) {
        const dt = lastShapeAt ? Math.min(64, clock - lastShapeAt) : 0;
        lastShapeAt = clock;
        const alpha = cursorSmoothMs <= 0 || dt <= 0 ? 1 : 1 - Math.exp(-dt / cursorSmoothMs);
        const next = Row.smoothShapes(renderShape.length ? shapeByKey : null, keys, target, alpha);
        renderShape = next.shapes;
        shapeByKey = next.byKey;
        return next.moving;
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
        if (!dock.startupDone) {
            suppressStartupHover(x);
            return;
        }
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
    // No hover before the startup reveal is done (parity 18b): the cursor is
    // kept, the row stays at rest. A host seed is replayed after the dance.
    property var pendingStartupPointer: null
    function suppressStartupHover(x) {
        if (x !== undefined) seedCursor(x);
        hoverIntent.stop();
        hoverInside = false;
        hoverActive = false;
        frames.stop();
        dirty = false;
        dock.setTooltip(-1, 0);
        clearPose();
        cancelZoomRamp();
        dock.hoverLost();
    }
    function replayStartupPointer() {
        const point = pendingStartupPointer;
        pendingStartupPointer = null;
        if (point === null || !hostPointerInside) return;
        dock.frameQueue.after(1, () => {
            if (dock.startupDone && hostPointerInside) magnify(point);
        });
    }
    function hostSeed(x, y) {
        hostPointerInside = true;
        hostCrossingsSeen = true;
        if (!dock.startupDone) {
            pendingStartupPointer = x;
            suppressStartupHover(x);
            return;
        }
        magnify(x);
    }
    function hostLeft() {
        pendingStartupPointer = null;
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
        clearPose();
        cancelZoomRamp();
        dock.publish(true);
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
        clearPose();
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
            if (!mag.dock.startupDone || !mag.hoverInside || mag.dock.zoomFrozen() || mag.dock.displayTiles.length === 0) return;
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
    // `fromRow`: woken by the row changing under a parked cursor (a tile
    // entering or leaving, an auto-fit step), not by the cursor: the shapes'
    // first step then spans one frame, not the capped gap since the last
    // move, which took a new tile two thirds of the way in one frame. It
    // keeps a held pose until a frame moves it (frame()): any new row array
    // wakes it (a window's title), and dropping the exact rasters for that
    // frame flashed every magnified icon.
    function schedule(fromRow) {
        dirty = true;
        if (fromRow !== true) settled = false;
        if (!frames.running) {
            clockBase = clock + (stoppedAt > 0 ? Math.max(0, Date.now() - stoppedAt) : 0);
            if (fromRow === true && lastShapeAt > 0) lastShapeAt = clockBase;
            stats.last = 0;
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
        const gap = stats.note(clock);
        if (gap > 50)
            console.log(`[dock-frames] long ${gap.toFixed(1)}ms at frame ${stats.count()} zoom=${zoomAmount.toFixed(3)} target=${zoomTarget} inside=${hoverInside} cursor=${cursorX.toFixed(0)}`);
        dirty = false;
        if (!dock.startupDone) {
            frames.stop();
            return;
        }
        if (dock.zoomFrozen()) {
            freeze(true);
            return;
        }
        const held = settled ? poses : null;
        advanceZoom();
        applyHover();
        if (held && !Row.samePoses(held, poses)) settled = false;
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
            clearPose();
            dock.hoverFrame({}, -1);
            dock.setTooltip(-1, 0);
            dock.sendPlate(2 * g.padX, magnifying);
            dock.sendInput(2 * g.padX, dock.inputHeight);
            return;
        }
        const bw = dock.widths;
        const keys = tiles.map(tile => dock.keyOf(tile));
        // Mid-slide (a tile entering or leaving, a slot's flip) the rest row is
        // drawn rowShift and each tile's flip away from where it now rests:
        // the envelope reads the row where it is drawn, so the zoom under the
        // cursor carries on rather than jumping to the row's new place.
        const slide = dock.rowShift;
        const flips = dock.tileFlips();
        const restCentres = Row.magnifiedRow(bw, bw.map(() => 1), g.tileGap).restCentres;
        // A tile leaving eases back to rest scale before its slot goes, so its
        // slot takes no magnified width with it.
        const target = tiles.map((tile, i) => tile.kind === "separator" || tile.exiting ? 0
            : Envelope.cellZoomFalloff(cursorX - (centre + restCentres[i] + slide + (flips[keys[i]] || 0)),
                                       g.falloffRadius, g.base + g.tileGap));
        shapesSettling = advanceShapes(target, keys);
        const s = renderShape.map((shape, i) => tiles[i].kind === "separator" ? 1 : 1 + g.zoomBump * zoomAmount * shape);
        const row = Row.magnifiedRow(bw, s, g.tileGap);
        const shapeMass = renderShape.reduce((a, v) => a + v, 0);
        const envelope = row.total + 2 * g.padX;
        const plateAmount = zoomAmount === 0 && zoomTarget === 1
            ? 0 : Math.max(zoomAmount, zoomAmountAt(clock + plateLeadMs));
        const plateEnvelope = Math.max(row.rest + g.base * g.zoomBump * plateAmount * shapeMass + 2 * g.padX, envelope);
        const dockLeft = centre - (row.rest + 2 * g.padX) / 2;
        let nearest = -1;
        let nearestDistance = Infinity;
        let nearestX = 0;
        const offsets = {};
        const pose = {};
        for (let i = 0; i < n; i++) {
            const visualCentre = centre + row.centres[i] + slide + (flips[keys[i]] || 0);
            offsets[keys[i]] = visualCentre - centre;
            pose[keys[i]] = { scale: s[i], shift: row.shifts[i] };
            if (tiles[i].kind !== "separator") {
                const distance = Math.abs(cursorX - visualCentre);
                if (distance < nearestDistance) {
                    nearest = i;
                    nearestDistance = distance;
                    nearestX = visualCentre - dockLeft;
                }
            }
        }
        scales = s;
        tx = row.shifts;
        poses = pose;
        dock.hoverFrame(offsets, nearest);
        dock.setTooltip(hoverInside ? nearest : -1, nearestX);
        // The plate is centred: mid-slide it is the envelope less the slide on
        // either side, so its edges ride with the row's (streamed whole it
        // jumped a slot wide the frame a tile entered while the icons slid);
        // the input region covers the row wherever it is drawn.
        dock.sendPlate(plateEnvelope - 2 * slide, true);
        dock.sendInput(envelope + 2 * Math.abs(slide), dock.inputHoverHeight);
    }
}
