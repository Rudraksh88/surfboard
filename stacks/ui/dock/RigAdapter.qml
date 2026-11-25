// Parity rig adapter (~/dev/surfboard-grid-rig/parity, "Frontend adapter
// contract"): with SURFBOARD_DOCK_RIG set to the driver's URL, long-poll it for
// commands and answer them as the WebKit adapter does. Inert otherwise.
import QtQuick
import Quickshell
import "lib/keyframes.mjs" as Keyframes

QtObject {
    id: rig
    required property var dock
    required property var panel
    required property Item content
    required property var motion
    required property var tileSet
    property var magnifier: null
    readonly property string url: Quickshell.env("SURFBOARD_DOCK_RIG") || ""
    property var lastMove: null
    // On from load, as the WebKit adapter's, so the first trace_stop also
    // returns the startup traffic.
    property bool tracing: url !== ""
    property var events: []
    readonly property real started: Date.now()

    function now() { return Date.now() - started; }

    function pointerMoved(x, y) {
        lastMove = { x: x, y: y, t: now() };
        if (tracing) events.push({ t: lastMove.t, in: "move", x: x, y: y });
    }
    function pointerEvent(type, x, y) {
        if (tracing) events.push({ t: now(), in: type, x: x, y: y });
    }
    function wheelEvent(x, y, angle, pixel) {
        if (tracing) events.push({ t: now(), in: "wheel", x: x, y: y, angle: angle, pixel: pixel });
    }
    function traceOut(message) {
        if (tracing) events.push({ t: now(), out: message });
    }

    function tiles() {
        const out = [];
        for (let i = 0; i < dock.displayTiles.length; i++) {
            const tile = dock.displayTiles[i];
            if (tile.placeholder) continue;
            const windows = tile.windows || [];
            const words = ["icon"];
            if (tile.kind === "separator") words.push("sep");
            else if (windows.length) {
                words.push("running");
                if (windows.some(w => w.active)) words.push("active");
                if (windows.every(w => w.minimized)) words.push("minimized");
            } else words.push("idle");
            const x = dock.tileLeft(i);
            const y = panel.height - dock.geometry.padBottom - dock.bottomFill - dock.geometry.base;
            out.push({ i: i, label: tile.kind === "separator" ? "Separator" : tile.name, cls: words.join(" "),
                       x: x, y: y, w: dock.widths[i], h: dock.geometry.base });
        }
        return out;
    }

    // `frames_start` / `frames_stop`: per presented frame, each tile's drawn
    // centre and size, the zoom and the plate width last sent, for checking
    // motion between frames (which shots cannot show).
    property var frameLog: []
    property bool recording: false
    // Sampled after the frame's animations ran (the state that syncs and
    // renders), not from a FrameAnimation of its own, which can tick before
    // the magnifier's.
    property Connections recorder: Connections {
        target: rig.recording ? rig.content.Window.window : null
        function onAfterAnimating() {
            rig.frameLog.push({ t: rig.now(), plate: rig.dock.lastPlate, zoom: rig.magnifier ? rig.magnifier.zoomAmount : 0,
                                shift: rig.dock.rowShift, base: rig.dock.layoutGeometry.base,
                                tiles: rig.dock.rigPoses() });
        }
    }

    function answer(command) {
        switch (command.op) {
        case "frames_start":
            frameLog = [];
            recording = true;
            return { on: true };
        case "frames_stop": {
            recording = false;
            const list = frameLog;
            frameLog = [];
            return { frames: list };
        }
        case "ping":
            return { ready: dock.startupDone, tiles: dock.displayTiles.length, dpr: content.dpr, inner: [panel.width, panel.height] };
        case "tiles":
            return { tiles: tiles() };
        case "origin":
            // Wall-clock ms of this adapter's t = 0.
            return { ms: started };
        case "lastmove":
            return { move: lastMove };
        case "measure": {
            // Tooltip-text widths under Qt font variants, against the page's CSS.
            const family = command.family || dock.systemFont || Qt.application.font.family;
            const variants = {
                plain: "font.weight: 660",
                opsz: "font.weight: 660; font.variableAxes: ({ \"opsz\": 19 })",
                wght: "font.weight: 660; font.variableAxes: ({ \"wght\": 660 })",
                both: "font.weight: 660; font.variableAxes: ({ \"wght\": 660, \"opsz\": 19 })",
                w700: "font.weight: 700"
            };
            const widths = {};
            for (const key in variants) {
                const metrics = Qt.createQmlObject(`import QtQuick; TextMetrics { font.family: "${family}"; font.pixelSize: 14; font.letterSpacing: -0.2; ${variants[key]} }`, rig);
                widths[key] = {};
                for (const name of command.names) { metrics.text = name; widths[key][name] = metrics.advanceWidth; }
                metrics.destroy();
            }
            return { widths: widths, family: family };
        }
        case "trace_start":
            events = [];
            tracing = true;
            return { on: true, hooked: true };
        case "trace_stop": {
            tracing = false;
            const list = events;
            events = [];
            return { events: list };
        }
        case "release":
            motion.release(command.name);
            return { released: true };
        default:
            return { error: "unknown op " + command.op };
        }
    }

    // Commands that answer after frames pass (the WebKit adapter's arm/seek).
    function answerLater(command, reply) {
        if (command.op === "arm") {
            // Hold the named animation at t = 0 from now (one that starts
            // later is held from its first frame), and answer once it runs.
            const until = Date.now() + (command.timeout || 8000);
            motion.hold = { name: command.name, t: 0 };
            const check = () => {
                const found = motion.count(command.name);
                if (found > 0) {
                    motion.run();
                    const iterations = Keyframes.iterationsOf(command.name);
                    afterFrames(2, 0, () => reply({ found: found, duration: Keyframes.durationOf(command.name),
                                                      iterations: isFinite(iterations) ? iterations : null }));
                } else if (Date.now() < until) {
                    dock.setTimer(check, 16);
                } else {
                    if (motion.hold && motion.hold.name === command.name) motion.hold = null;
                    reply({ found: 0 });
                }
            };
            check();
            return true;
        }
        if (command.op === "seek") {
            if (motion.hold && motion.hold.name === command.name) motion.hold = { name: command.name, t: command.t };
            afterFrames(2, 30, () => reply({ seeked: motion.count(command.name), t: command.t }));
            return true;
        }
        return false;
    }
    // Two frames of the motion clock, then `delay` ms.
    function afterFrames(count, delay, done) {
        const target = motion.tick + count;
        const wait = () => {
            if (motion.tick >= target) dock.setTimer(done, delay);
            else dock.setTimer(wait, 8);
        };
        motion.run();
        wait();
    }

    function poll() {
        const request = new XMLHttpRequest();
        request.onreadystatechange = () => {
            if (request.readyState !== XMLHttpRequest.DONE) return;
            let command = null;
            try { command = JSON.parse(request.responseText); } catch (e) {}
            if (command && command.op) {
                const post = result => {
                    const reply = new XMLHttpRequest();
                    reply.open("POST", url + "/result");
                    reply.send(JSON.stringify(Object.assign({ id: command.id }, result)));
                };
                if (!answerLater(command, post)) post(answer(command));
            }
            // Back off while the driver is not answering.
            retry.interval = request.status === 200 ? 10 : 250;
            retry.restart();
        };
        request.open("GET", url + "/cmd");
        request.send();
    }

    property Timer retry: Timer {
        interval: 10
        onTriggered: rig.poll()
    }

    Component.onCompleted: if (url) poll()
}
