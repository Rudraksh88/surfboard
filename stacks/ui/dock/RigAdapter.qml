// Parity rig adapter (~/dev/surfboard-grid-rig/parity, "Frontend adapter
// contract"): with SURFBOARD_DOCK_RIG set to the driver's URL, long-poll it for
// commands and answer them as the WebKit adapter does. Inert otherwise.
import QtQuick
import Quickshell

QtObject {
    id: rig
    required property var dock
    required property var panel
    required property Item content
    readonly property string url: Quickshell.env("SURFBOARD_DOCK_RIG") || ""
    property var lastMove: null
    property bool tracing: false
    property var events: []
    readonly property real started: Date.now()

    function now() { return Date.now() - started; }

    function pointerMoved(x, y) {
        lastMove = { x: x, y: y, t: now() };
        if (tracing) events.push({ t: lastMove.t, in: "move", x: x, y: y });
    }
    function traceOut(message) {
        if (tracing) events.push({ t: now(), out: message });
    }

    function tiles() {
        const out = [];
        for (let i = 0; i < dock.tiles.length; i++) {
            const tile = dock.tiles[i];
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

    function answer(command) {
        switch (command.op) {
        case "ping":
            return { ready: dock.startupSent, tiles: dock.tiles.length, dpr: content.dpr, inner: [panel.width, panel.height] };
        case "tiles":
            return { tiles: tiles() };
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
        default:
            // arm / seek / release: keyframe animations arrive in slice 3.
            return { found: 0 };
        }
    }

    function poll() {
        const request = new XMLHttpRequest();
        request.onreadystatechange = () => {
            if (request.readyState !== XMLHttpRequest.DONE) return;
            let command = null;
            try { command = JSON.parse(request.responseText); } catch (e) {}
            if (command && command.op) {
                const reply = new XMLHttpRequest();
                reply.open("POST", url + "/result");
                reply.send(JSON.stringify(Object.assign({ id: command.id }, answer(command))));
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
