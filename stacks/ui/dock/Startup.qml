// The startup reveal (docs/qml-dock-parity.md section 18), App.svelte's sequence
// as written. The tiles exist but stay invisible until the row and its centre
// have settled and the icons have decoded; then the plate comes up and, 55 ms
// later, every icon and separator springs in, staggered. Hover, the dots and
// the row's transitions wait for `done`. A dock the host keeps hidden at
// startup gets its resting plate and decodes now and dances after the reveal.
// A watchdog (lib/startup-gate.mjs) runs the reveal itself, and logs the gate,
// if the dock sits on screen without it.
import QtQuick
import Quickshell
import "lib/startup-gate.mjs" as Gate

QtObject {
    id: startup
    required property var dock
    required property var tileSet
    required property var motion
    required property var magnifier
    required property var visibility

    // App.svelte startupMounted / startupReveal / startupDone.
    property bool mounted: false
    property bool reveal: false
    property bool done: false
    // The plate's resting width goes out from here on (showStartupPlate).
    property bool plateShown: false
    property bool pending: false
    property bool layoutSignaled: false
    property bool completionSignaled: false
    // A hide or watchdog rescue supersedes all callbacks of the old attempt.
    property int attempt: 0
    property var revealTimer: null
    property var springKeys: []

    readonly property int iconMs: 760
    readonly property int staggerMs: 22
    readonly property int staggerCap: 100
    readonly property int plateLeadMs: 55
    readonly property int decodeTimeoutMs: 90
    readonly property int settleMs: 90
    readonly property int stackTimeoutMs: 2000

    property bool revealDebug: false
    property real revealStartedAt: 0
    readonly property FrameStats stats: FrameStats {}

    // The gate's last step and how often it was evaluated: the watchdog's
    // warning and SURFBOARD_REVEAL_DEBUG's `[startup]` lines carry them.
    property string step: "init"
    property int evaluations: 0
    // Test scaffold, SURFBOARD_STARTUP_STALL=1: the first reveal scheduled
    // loses its chain with `pending` left set, the stall the watchdog covers.
    readonly property bool stallTest: Quickshell.env("SURFBOARD_STARTUP_STALL") === "1"
    property bool stallUsed: false

    function gateState() {
        return {
            step: step, attempt: attempt, evaluations: evaluations, mounted: mounted, pending: pending,
            decoded: decoded, decoding: decoding, waiters: decodeWaiters.length,
            layoutSignaled: layoutSignaled, plateShown: plateShown,
            ready: tileSet.ready, tiles: tileSet.display.length, slideReady: dock.slideReady,
            stacked: dock.iconsStacked, stackWaiting: stackWaiting,
            hidden: visibility.hidden, sliding: visibility.sliding,
            frameQueue: dock.frameQueue.pending.length
        };
    }
    function trace(name) {
        step = name;
        if (revealDebug && !done) console.log(`[startup] ${Gate.gateLine(gateState())}`);
    }

    // On screen at rest, everything in place, and no reveal: normally a few
    // frames; past WATCHDOG_MS the reveal was lost.
    readonly property bool watchdogEligible: Gate.watchdogEligible({
        done: done, reveal: reveal, ready: tileSet.ready, tiles: tileSet.display.length,
        slideReady: dock.slideReady, stackWaiting: stackWaiting,
        hidden: visibility.hidden, sliding: visibility.sliding
    })
    onWatchdogEligibleChanged: watchdogEligible ? watchdog.restart() : watchdog.stop()
    readonly property Timer watchdog: Timer {
        interval: Gate.WATCHDOG_MS
        onTriggered: startup.rescue()
    }
    function rescue() {
        if (!watchdogEligible) return;
        console.warn(`[startup] watchdog: on screen ${Gate.WATCHDOG_MS} ms without the startup reveal; running it now. `
            + Gate.gateLine(gateState()));
        const token = startAttempt();
        mounted = true;
        signalLayout();
        // The plate first, then the icons once the window maps above it.
        showPlate();
        if (abandoned(token, "rescue:plate")) return;
        whenStacked(() => {
            if (!abandoned(token, "rescue:stacked")) begin();
        });
    }

    // The page's startup effect: re-run on the row, slideReady and the hidden
    // state.
    function evaluate() {
        if (done) return;
        evaluations++;
        if (!tileSet.ready || !dock.slideReady) {
            trace("evaluate:waiting");
            return;
        }
        if (tileSet.display.length === 0) {
            done = true;
            signalLayout();
            signalComplete();
            return;
        }
        mounted = true;
        // The host hears the layout is settled before the reveal: that
        // message is what lets a hidden-mode cold start reveal.
        signalLayout();
        if (visibility.hidden) {
            // Ship the resting plate now (the host would otherwise reveal the
            // early width and snap-expand it on screen) and warm the icons.
            trace("evaluate:hidden");
            showPlate();
            decode(null);
            return;
        }
        trace("evaluate:schedule");
        scheduleReveal();
    }

    function signalLayout() {
        if (layoutSignaled) return;
        layoutSignaled = true;
        dock.frameQueue.after(1, () => dock.send({ type: "startupdone" }));
    }
    function signalComplete() {
        if (completionSignaled) return;
        completionSignaled = true;
        dock.send({ type: "startuprevealdone" });
    }

    function showPlate() {
        if (plateShown) return;
        plateShown = true;
        dock.publish();
    }

    // Every icon raster decoded, or 90 ms; memoised, so the cold-start warm
    // and the dance share one pass.
    property bool decoded: false
    property bool decoding: false
    property var decodeWaiters: []
    function decode(then) {
        if (decoded) {
            if (then) then();
            return;
        }
        trace("decode:start");
        if (then) decodeWaiters.push(then);
        if (decoding) return;
        decoding = true;
        const until = Date.now() + decodeTimeoutMs;
        const poll = () => {
            if (!dock.iconsDecoded() && Date.now() < until) {
                dock.setTimer(poll, 8);
                return;
            }
            decoded = true;
            decoding = false;
            trace("decode:done");
            const waiters = decodeWaiters;
            decodeWaiters = [];
            for (const fn of waiters) fn();
        };
        poll();
    }

    // The icons never show before the window is above the plate: this surface
    // maps on setIconsStacked, so the gate is open once it is mapped; a plate
    // that never comes up must not hold the icons forever.
    property var stackCallback: null
    readonly property bool stackWaiting: stackCallback !== null
    readonly property Timer stackDeadline: Timer {
        interval: startup.stackTimeoutMs
        onTriggered: startup.finishStackWait()
    }
    readonly property Connections stackingChanges: Connections {
        target: startup.dock
        function onIconsStackedChanged() {
            if (startup.stackWaiting && startup.dock.iconsStacked) startup.finishStackWait();
        }
    }
    function cancelStackWait() {
        stackCallback = null;
        stackDeadline.stop();
    }
    function finishStackWait() {
        const then = stackCallback;
        cancelStackWait();
        if (then) then();
    }
    function whenStacked(then) {
        // One wait per attempt; a new wait replaces the old one.
        cancelStackWait();
        if (dock.iconsStacked) {
            then();
            return;
        }
        stackCallback = then;
        stackDeadline.start();
    }

    function stopped() { return done || reveal || visibility.hidden; }

    function startAttempt() {
        attempt++;
        pending = true;
        cancelStackWait();
        return attempt;
    }
    function abandoned(token, stage) {
        if (token !== attempt) return true;
        if (!stopped()) return false;
        pending = false;
        trace(stage + ":stopped");
        return true;
    }
    readonly property Connections visibilityChanges: Connections {
        target: startup.visibility
        function onHiddenChanged() {
            if (!startup.visibility.hidden || startup.done || startup.reveal) return;
            if (!startup.pending && !startup.stackWaiting) return;
            startup.attempt++;
            startup.pending = false;
            startup.cancelStackWait();
            startup.trace("cancel:hidden");
        }
    }

    function scheduleReveal() {
        if (reveal || done || pending) {
            if (pending) trace("schedule:already-pending");
            return;
        }
        const token = startAttempt();
        if (stallTest && !stallUsed) {
            stallUsed = true;
            trace("schedule:stall-test");
            return;
        }
        trace("schedule");
        decode(() => {
            if (abandoned(token, "decoded")) return;
            showPlate();
            if (abandoned(token, "plate")) return;
            let lead = false;
            let stacked = false;
            const proceed = () => {
                if (!lead || !stacked) return;
                if (abandoned(token, "proceed")) return;
                trace("proceed");
                dock.frameQueue.after(1, () => {
                    if (abandoned(token, "frame-1")) return;
                    dock.frameQueue.after(1, () => {
                        if (abandoned(token, "frame-2")) return;
                        begin();
                    });
                });
            };
            dock.setTimer(() => { lead = true; proceed(); }, plateLeadMs);
            whenStacked(() => { stacked = true; proceed(); });
        });
    }

    function begin() {
        const keys = tileSet.display.map(g => tileSet.keyOf(g)).filter(Boolean);
        trace("begin");
        pending = false;
        tileSet.setRevealKeys(keys);
        dock.send({ type: "startuprevealstarted" });
        reveal = true;
        revealStartedAt = Date.now();
        stats.reset();
        // Every icon and separator, in row order: the stagger counts both.
        springKeys = keys;
        keys.forEach((key, i) => motion.start(key, "startup", "startup-icon", Math.min(i, staggerCap) * staggerMs));
        if (revealDebug)
            console.log(`[startup] icons=${keys.length}`
                + (visibility.scheduledAt > 0 ? ` sinceSlide=${(revealStartedAt - visibility.scheduledAt).toFixed(0)}ms` : ""));
        const lastDelay = Math.min(Math.max(0, keys.length - 1), staggerCap) * staggerMs;
        dock.clearTimer(revealTimer);
        revealTimer = dock.setTimer(finishReveal, iconMs + lastDelay + settleMs);
    }

    function finishReveal() {
        // The parity rig holding the springs at a phase keeps the reveal open.
        if (motion.hold && motion.hold.name === "startup-icon") {
            revealTimer = dock.setTimer(finishReveal, 100);
            return;
        }
        revealTimer = null;
        const revealed = new Set(tileSet.revealKeys || []);
        const late = tileSet.display.map(g => tileSet.keyOf(g)).filter(key => key && !revealed.has(key));
        tileSet.enterLate(late);
        done = true;
        reveal = false;
        tileSet.setRevealKeys(null);
        stats.report("startup");
        signalComplete();
        magnifier.replayStartupPointer();
        const keys = springKeys;
        springKeys = [];
        dock.frameQueue.after(1, () => { for (const key of keys) motion.stop(key, "startup"); });
    }

    // The springs' frames, for the frame statistics.
    readonly property Connections frames: Connections {
        target: startup.reveal && startup.stats.enabled ? startup.motion : null
        function onTickChanged() { startup.stats.note(startup.motion.now); }
    }
}
