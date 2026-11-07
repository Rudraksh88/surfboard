// The hide/reveal slide and the reveal gate (docs/qml-dock-parity.md sections
// 17, 10a and 24), App.svelte's code as written. One frame clock moves the row
// and streams the same eased progress to the host, which relays it to the
// plate (`slide p travel`), so both surfaces present the same position. The
// host gates the stream and the acks by generation.
import QtQuick
import "lib/slide.mjs" as Slide
import "lib/keyframes.mjs" as Keyframes

Item {
    id: vis
    required property var dock
    required property var magnifier
    required property var popups

    // The page's dockHidden: the row parked off screen (the hidden class).
    property bool hidden: false
    // The host's input gate on the WebKit window, which this surface's mask
    // carries: no input from a hide until the reveal has landed.
    property bool inputGated: false
    // visibilityRevealGeneration: the reveal being prepared or run.
    property real revealGeneration: 0

    // The ramp (slideGeneration, slideProgress, slideFrom, slideTarget, ...).
    property real generation: 0
    property real progress: 1
    property real from: 1
    property real target: 1
    property real start: -1
    property real duration: 0
    property real travel: 0
    property real lastStreamed: -1
    // 1 / -1: the reveal's / hide's finish, due on the frame after the last
    // ramp frame. A new ramp cancels it (it must not swallow the new ramp).
    property int finishing: 0
    readonly property bool sliding: ramp.running

    // .dock's height plus the edge gap: the hidden class's calc(100% + 12px).
    readonly property real liveTravel: dock.layoutGeometry.base + dock.geometry.padBottom + dock.bottomFill + Slide.VISIBILITY_EDGE_GAP
    // The row's offset below its rest: the hidden class, or the ramp's inline
    // translate. No opacity is involved, as in the page.
    readonly property real offset: hidden ? liveTravel : Slide.slideOffset(progress, travel)
    // A bouncing tile's extra track below the edge (parity 10a), so its hop
    // stays under the edge with the row at its hidden rest, which is the
    // edge gap below it. Parked hidden: any launch animation at full zoom, so
    // a launch starting or the setting changing needs no re-park. During a
    // ramp: linear in its progress from where the track was to where it must
    // end (lib/slide.mjs trackOffset), so the icon keeps a constant ratio of
    // the row's speed. Hop heights come from the keyframes (dock.hopAbove).
    property real trackFrom: 0
    property real trackEnd: 0
    // Device-pixel rounding of the row and the tile.
    readonly property real trackMargin: 2
    readonly property real parkedTrack: trackFor(Keyframes.launchNames(), 1)
    readonly property real bounceOffset: hidden && progress === 0
        ? parkedTrack
        : Slide.trackOffset(progress, from, target, trackFrom, trackEnd)
    function trackFor(names, zoom) {
        const above = dock.hopAbove(names, dock.layoutGeometry.base, 1 + dock.geometry.zoomBump * zoom);
        return Math.max(0, Math.ceil(above - Slide.VISIBILITY_EDGE_GAP + trackMargin));
    }
    // What a ramp's hidden end needs: the hops that can be running, at the
    // zoom then.
    function needAt(zoom) { return trackFor(dock.hopNames(), zoom); }

    // SURFBOARD_REVEAL_DEBUG=1 ([slide] lines) and the SURFBOARD_SLIDE_STALL_MS
    // test scaffold: a main-thread stall between scheduling a reveal ramp and
    // its first frame, which must delay the slide, never skip it.
    property bool revealDebug: false
    property int stallMs: 0
    property real scheduledAt: 0
    property real firstGap: -1
    property int frameCount: 0
    readonly property FrameStats stats: FrameStats {}

    function animationMs() { return (dock.behaviorSettings.visibility || {}).animation_ms; }

    // --- host entries ---------------------------------------------------------
    property int prepareToken: 0
    function setState(isHidden, generationArg) {
        const gen = Math.max(0, Math.trunc(Number(generationArg) || 0));
        prepareToken++;
        if (isHidden) {
            revealGeneration = 0;
            magnifier.pendingStartupPointer = null;
            popups.dismiss();
            inputGated = true;
            if (!gen || hidden || !dock.startupDone) {
                // Cold start, resync, or nothing on screen to animate: land the
                // end state. Acking the generation releases the host's timer.
                magnifier.resetZoomState();
                landSlide(false);
                hidden = true;
                if (gen) dock.send({ type: "hidefinished", generation: gen });
                return;
            }
            // Streamed hide: the zoom gets ordinary leave semantics, so a
            // magnified row eases to rest WITH the slide (never a hard reset:
            // that was the dodge glitch).
            magnifier.resetZoom();
            startRamp(0, gen);
            return;
        }
        if (!gen) {
            // A visible-state resync (the surface restarted), not a reveal; an
            // in-flight generation is left alone.
            if (hidden && !revealGeneration) {
                landSlide(true);
                hidden = false;
            }
            if (!hidden && !ramp.running && !revealGeneration) inputGated = false;
            return;
        }
        revealGeneration = gen;
        if (ramp.running || (!hidden && progress < 1)) {
            // Mid-hide reversal: frames are flowing and the row is on screen,
            // so keep ramping until the host starts the reveal.
            dock.send({ type: "revealready", generation: gen });
            return;
        }
        // Prepare: hold the hidden pose across two frames; the host starts the
        // reveal with its own call, so a late frame cannot consume the slide.
        landSlide(false);
        hidden = true;
        const token = prepareToken;
        dock.frameQueue.after(2, () => {
            if (token !== prepareToken || !hidden || revealGeneration !== gen) return;
            dock.send({ type: "revealready", generation: gen });
        });
    }

    function startReveal(generationArg, x, y) {
        const gen = Math.max(0, Math.trunc(Number(generationArg) || 0));
        if (!gen || revealGeneration !== gen) return false;
        if (hidden) {
            // The hidden pose becomes the identical inline start pose in the
            // same frame. A bouncing tile's track drops from the parked worst
            // case to what its hop needs at this zoom, still off screen.
            progress = 0;
            travel = liveTravel;
            from = 0;
            target = 0;
            trackFrom = needAt(magnifier.zoomAmount);
            trackEnd = trackFrom;
            hidden = false;
        }
        startRamp(1, gen);
        if (stallMs > 0) {
            const until = Date.now() + stallMs;
            while (Date.now() < until) {}
        }
        // An edge reveal carries the compositor's pointer: arm the hover ramp
        // with the slide. Input stays gated until the reveal lands.
        if (x !== null && y !== null && x !== undefined && y !== undefined && isFinite(x) && isFinite(y))
            magnifier.hostSeed(Number(x), Number(y));
        return true;
    }

    // The startup rescue (Startup.qml): the plate is up without this
    // surface's slide. Land the row on screen, ending a running ramp only
    // with `cutRamp` (a ramp that went quiet); true if the row was not at
    // rest on screen.
    function landShown(cutRamp) {
        if (!hidden && progress === 1 && !ramp.running) return false;
        if (!hidden && ramp.running && !cutRamp) return false;
        landSlide(true);
        hidden = false;
        inputGated = false;
        revealGeneration = 0;
        return true;
    }

    // --- the ramp ---------------------------------------------------------------
    function landSlide(shown) {
        cancelRamp();
        progress = shown ? 1 : 0;
        from = progress;
        target = progress;
        trackFrom = shown ? 0 : parkedTrack;
        trackEnd = trackFrom;
    }
    function cancelRamp() {
        finishing = 0;
        ramp.stop();
    }

    function startRamp(to, gen) {
        if (stats.count() > 0) stats.report(target === 1 ? "slide-in-cut" : "slide-out-cut", 4);
        generation = gen;
        trackFrom = bounceOffset;
        from = progress;
        target = to;
        // t0 belongs to the first frame, not to this call: a stall in between
        // must delay the slide, not count as elapsed slide time.
        start = -1;
        scheduledAt = Date.now();
        firstGap = -1;
        frameCount = 0;
        duration = Slide.rampDurationMs(animationMs(), from, target);
        // Hidden at its end, the track must clear a bounce at the zoom then.
        // A hide eases the zoom out, so one at least as long as that ease
        // ends at rest.
        trackEnd = to === 1 ? 0 : needAt(duration >= magnifier.zoomOutMs ? 0 : magnifier.zoomAmount);
        travel = liveTravel;
        lastStreamed = -1;
        // Always a fresh schedule: a pending finish belongs to the old ramp.
        finishing = 0;
        stats.reset();
        if (!ramp.running) ramp.start();
    }

    function stream(value) {
        const p = Math.min(1, Math.max(0, value));
        if (p === lastStreamed) return;
        lastStreamed = p;
        // The plate walks the same rigid displacement; the bounce clearance
        // is the tile's own and stays out of it.
        dock.send({ type: "slideprogress", generation: generation, p: p, travel: travel });
    }

    FrameAnimation {
        id: ramp
        onTriggered: vis.frame(ramp.elapsedTime * 1000)
    }

    function frame(now) {
        if (finishing !== 0) {
            finish();
            return;
        }
        if (start < 0) {
            start = now;
            firstGap = Date.now() - scheduledAt;
        }
        const elapsed = now - start;
        frameCount++;
        stats.note(now);
        const done = duration <= 0 || elapsed >= duration;
        progress = done ? target : Slide.slideEaseAt(from, target, duration, elapsed);
        if (!done) {
            stream(Slide.slideEaseAt(from, target, duration, elapsed + Slide.PLATE_LEAD_MS));
            return;
        }
        if (revealDebug)
            console.log(`[slide] to=${target} dur=${duration.toFixed(0)} firstGap=${firstGap.toFixed(1)} `
                + `frames=${frameCount} elapsed=${elapsed.toFixed(0)} travel=${travel}`);
        if (target === 1) {
            // The icons land first; the plate's final value and the ack
            // follow one frame later, so the plate never shows without them.
            // The mask goes out with this frame, before the host opens the
            // edge strip's hole.
            inputGated = false;
            finishing = 1;
        } else {
            stream(0);
            // The fully off-screen frame presents before the teardown.
            finishing = -1;
        }
    }

    function finish() {
        const kind = finishing;
        finishing = 0;
        ramp.stop();
        stats.report(kind === 1 ? "slide-in" : "slide-out", 4);
        if (kind === 1) {
            if (target !== 1) return;
            stream(1);
            revealGeneration = 0;
            dock.send({ type: "revealfinished", generation: generation });
            return;
        }
        if (target !== 0) return;
        hidden = true;
        dock.send({ type: "hidefinished", generation: generation });
        // A hide can land mid-ease (the slide is shorter than the zoom-out):
        // normalize off screen on a timer (frames may stop, timers do not).
        if (magnifier.magnifying || magnifier.zoomAmount !== 0) {
            dock.setTimer(() => {
                if (hidden && (magnifier.magnifying || magnifier.zoomAmount !== 0)) magnifier.resetZoomState();
            }, 80);
        }
    }
}
