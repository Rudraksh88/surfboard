// The QML dock surface (docs/qml-dock-port.md, slice 1): the WebKit page's rest
// state, driven by the host over the JSON channel (src/dock_qml.rs). The host
// calls the page's window.__dock entries by name; this answers the ones the
// rest dock needs and posts the page's messages back (`layout`, `plate`,
// `input`, `mingeom`, the startup and visibility handshakes).
import QtQuick
import Quickshell
import Quickshell.Wayland
import Surfboard.Stacks.Native
import "lib/dock-geometry.mjs" as Geometry
import "lib/task-groups.mjs" as Groups

Scope {
    id: dock

    // Host state, as the page's entries receive it.
    property var pins: []
    property var tasks: []
    property var appMeta: ({})
    property var desktops: []
    property var layoutSettings: ({})
    property var surfaceSettings: ({})
    property var behaviorSettings: ({})
    property string mode: "floating"
    // CSS system-ui as the GTK side resolves it: the family Pango loads for the
    // fontconfig alias, which the host sends (not GTK's font name).
    property string systemFont: ""
    property bool iconsStacked: false
    property bool layoutReceived: false
    property bool hidden: false
    property bool startupSent: false

    // Mirrors App.svelte's GEOMETRY_OPTIONS / FIT_ICON_SIZE / GEOMETRY.
    readonly property var options: ({
        iconSize: layoutSettings.icon_size,
        maxZoom: layoutSettings.max_zoom,
        falloffRadius: layoutSettings.falloff_radius,
        tileGap: layoutSettings.tile_gap,
        padX: layoutSettings.side_padding,
        padTop: layoutSettings.top_padding,
        padBottom: layoutSettings.bottom_padding,
        indicatorSize: layoutSettings.indicator_size,
        indicatorBottomOffset: layoutSettings.indicator_offset,
        marginBottom: layoutSettings.floating_margin,
        reservedTopClearance: layoutSettings.reserved_top_clearance
    })
    readonly property string currentDesktopId: {
        const current = desktops.find(d => d.current);
        return current ? current.id : "";
    }
    readonly property var visibleTasks: behaviorSettings.current_desktop_only
        ? Groups.tasksOnCurrentDesktop(tasks, currentDesktopId) : tasks
    readonly property var tiles: Groups.buildTaskGroups(visibleTasks, pins, appMeta)
    readonly property int separatorCount: tiles.filter(t => t.kind === "separator").length
    readonly property real fitSize: layoutSettings.auto_fit_icons === false
        ? layoutSettings.icon_size
        : Geometry.fitIconSize(options, {
            iconCount: tiles.length - separatorCount,
            separatorCount: separatorCount,
            availableWidth: panel.width
        })
    readonly property var geometry: Geometry.dockGeometry(Object.assign({}, options, { iconSize: fitSize }))
    // The surface is sized from the configured, unfitted icon size, so an
    // auto-fit change never resizes it (port requirement).
    readonly property var configured: Geometry.dockGeometry(options)
    readonly property real bottomFill: mode === "docked" ? 0 : geometry.marginBottom

    // Rest row (App.svelte restRow): base widths, gaps, centred on the screen.
    readonly property var widths: tiles.map(t => t.kind === "separator" ? geometry.separatorWidth : geometry.base)
    readonly property real rowTotal: widths.reduce((sum, w) => sum + w, 0) + Math.max(0, tiles.length - 1) * geometry.tileGap
    readonly property real plateWidth: rowTotal + 2 * geometry.padX
    readonly property real rowCx: Math.round((panel.width - plateWidth) / 2)
    readonly property real plateHeight: geometry.plateHeight
    readonly property real inputHeight: plateHeight + bottomFill
    // The hover keep-zone height (App.svelte INPUT_HOVER_H).
    readonly property real inputHoverHeight: Math.max(inputHeight,
        bottomFill + geometry.padBottom + Math.ceil(geometry.base * (1 + geometry.zoomBump)) + 3)
    readonly property real panelWidth: panel.width
    // The input region last sent, which is also this surface's mask.
    property real inputW: 0
    property real inputH: 0
    readonly property real windowHeight: {
        const g = configured;
        const fill = mode === "docked" ? 0 : g.marginBottom;
        const tooltipH = 20 + 2 * ((surfaceSettings.tooltip || {}).padding_y || 6);
        const hover = g.plateHeight + Math.ceil(g.zoomBump * g.base) + tooltipH + g.tooltipGap + 8;
        const drag = 150 + g.padBottom + g.base / 2 + (g.base * 1.25) / 2 + 4;
        const bounce = g.padBottom + g.base + Geometry.hiddenLaunchBounceClearance(g.base, g.base * (1 + g.zoomBump));
        return Math.ceil(Math.max(hover, drag, bounce)) + fill;
    }

    function tileLeft(index) {
        let x = rowCx + geometry.padX;
        for (let i = 0; i < index; i++) x += widths[i] + geometry.tileGap;
        return x;
    }

    // --- host channel -----------------------------------------------------
    function send(message) {
        host.send({ msg: message });
        rig.traceOut(message);
    }

    readonly property var entries: ({
        setPins: list => { dock.pins = list || []; },
        setTasks: list => { dock.tasks = list || []; },
        setAppMeta: meta => { dock.appMeta = Object.assign({}, dock.appMeta, meta || {}); },
        setDesktops: list => { dock.desktops = list || []; },
        setLayoutSettings: settings => { dock.layoutSettings = settings || {}; dock.layoutReceived = true; },
        setSurfaceSettings: settings => { dock.surfaceSettings = settings || {}; },
        setBehaviorSettings: settings => { dock.behaviorSettings = settings || {}; },
        setMode: mode => { dock.mode = mode === "docked" ? "docked" : "floating"; },
        setIconsStacked: () => { dock.iconsStacked = true; },
        setVisibilityState: (hidden, generation) => dock.visibilityState(hidden, generation),
        startVisibilityReveal: (generation, x, y) => dock.startReveal(generation, x, y),
        setSystemFont: font => { dock.systemFont = (font && font.family) || ""; },
        seedPointer: (x, y) => magnifier.hostSeed(x, y),
        pointerLeft: () => magnifier.hostLeft()
    })

    HostChannel {
        id: host
        onReceived: message => {
            const entry = dock.entries[message.call];
            const result = entry ? entry.apply(null, message.args || []) : undefined;
            if (message.reply !== undefined) host.send({ reply: message.reply, value: Boolean(result) });
        }
        onDisconnected: Qt.quit()
    }

    Component.onCompleted: {
        Quickshell.watchFiles = false;
        dock.send({ type: "ready" });
    }

    // --- visibility (slice 5 animates it; here it is instant) ---------------
    function visibilityState(hidden, generation) {
        if (hidden) {
            dock.hidden = true;
            dock.send({ type: "hidefinished", generation: generation });
        } else {
            revealReady.generation = generation;
            revealReady.restart();
        }
    }
    function startReveal(generation, x, y) {
        if (!generation || generation !== revealReady.generation) return false;
        dock.hidden = false;
        // An edge reveal carries the compositor's pointer: arm the hover ramp
        // with the reveal (App.svelte startVisibilityReveal).
        if (x !== null && y !== null && x !== undefined && isFinite(x) && isFinite(y))
            magnifier.hostSeed(Number(x), Number(y));
        Qt.callLater(() => dock.send({ type: "revealfinished", generation: generation }));
        return true;
    }
    Timer {
        // The page crosses two frames before revealready.
        id: revealReady
        property real generation: 0
        interval: 34
        onTriggered: dock.send({ type: "revealready", generation: generation })
    }

    // --- streams to the host (deduped like the page) ------------------------
    property string lastLayout: ""
    property string lastPlate: ""
    property string lastInput: ""
    property string lastMinGeom: ""
    function publish() {
        if (!layoutReceived || panel.width <= 0) return;
        const g = geometry;
        const zone = Geometry.dockExclusiveZone({
            restingHeight: g.plateHeight,
            bottomFill: bottomFill,
            floatingMargin: g.marginBottom,
            topClearance: g.reservedTopClearance
        });
        const layout = { type: "layout", w: Math.round(panel.width), h: windowHeight, zone: zone, margin: g.marginBottom };
        const layoutKey = `${layout.w}:${layout.h}:${zone}:${layout.margin}`;
        if (layoutKey !== lastLayout) { lastLayout = layoutKey; lastInput = ""; send(layout); }
        // While hovering the frame loop owns the plate and input streams.
        if (magnifier.hoverActive || magnifier.magnifying) {
            magnifier.schedule();
        } else {
            sendPlate(plateWidth, false);
            sendInput(plateWidth, inputHeight);
        }
        const rects = [];
        let centre = -rowTotal / 2;
        tiles.forEach((tile, i) => {
            const mid = centre + widths[i] / 2;
            centre += widths[i] + g.tileGap;
            for (const w of tile.windows || []) {
                rects.push({ uuid: w.uuid, x: Math.round(panel.width / 2 + mid - g.base / 2),
                             y: 256 - bottomFill - g.padBottom - g.base, w: g.base, h: g.base });
            }
        });
        const minGeom = JSON.stringify(rects);
        if (minGeom !== lastMinGeom) { lastMinGeom = minGeom; send({ type: "mingeom", rects: rects }); }
    }
    // `snap`: the width is already a frame of the ramp, so the plate takes it
    // as-is; step changes at rest go out with false and the plate eases.
    function sendPlate(w, snap) {
        const plate = { type: "plate", w: Math.max(1, Math.round(w)), h: Math.max(1, Math.round(plateHeight)), snap: snap };
        const key = `${plate.w}:${plate.h}`;
        if (key === lastPlate) return;
        lastPlate = key;
        send(plate);
    }
    // Ceil, never round: the region must not sit inside the visible pill.
    function sendInput(w, h) {
        const input = { type: "input", w: Math.max(1, Math.ceil(w)), h: Math.max(1, Math.round(h)) };
        inputW = input.w;
        inputH = input.h;
        const key = `${input.w}:${input.h}`;
        if (key === lastInput) return;
        lastInput = key;
        send(input);
    }

    // --- tooltip (parity 5c): the native helper draws it; this measures ------
    property string lastTooltip: ""
    // The page measures in weight 660, in system-ui (Adwaita Sans on the user's
    // system, rig and live). Plain `font.weight` matches the page's widths within
    // 0.1 px for it; for a variable font whose named instances Qt does not match
    // (GitLab Sans live: 600/660/700 all measured Regular) only the wght axis
    // reaches 660, which in turn is 0.3 px narrow for Adwaita Sans. The wider of
    // the two holds in every case measured. No opsz: the CSS 'opsz' 19 changed
    // no page width.
    TextMetrics {
        id: tooltipMetrics
        font.family: dock.systemFont || Qt.application.font.family
        font.pixelSize: 14
        font.weight: 660
        font.letterSpacing: -0.2
    }
    TextMetrics {
        id: tooltipAxisMetrics
        font.family: tooltipMetrics.font.family
        font.pixelSize: 14
        font.weight: 660
        font.letterSpacing: -0.2
        font.variableAxes: ({ "wght": 660 })
    }
    function setTooltip(index, x) {
        const tile = index >= 0 ? tiles[index] : null;
        const name = tile && tile.kind !== "separator" ? (tile.name || "") : "";
        if (!startupSent || !magnifier.hoverInside || !name) {
            if (lastTooltip !== "0") {
                lastTooltip = "0";
                send({ type: "tooltip", visible: false, cx: 0, w: 1, h: 1, bottom: 0, name: "" });
            }
            return;
        }
        const pad = surfaceSettings.tooltip || {};
        const padX = pad.padding_x === undefined ? 15 : pad.padding_x;
        const padY = pad.padding_y === undefined ? 6 : pad.padding_y;
        tooltipMetrics.text = name;
        tooltipAxisMetrics.text = name;
        const textWidth = Math.max(tooltipMetrics.advanceWidth, tooltipAxisMetrics.advanceWidth);
        const offsetWidth = Math.round(textWidth + 2 * padX);
        const w = Math.min(340, Math.max(1, Math.ceil(offsetWidth + 4)));
        const h = Math.max(1, Math.ceil(18 + 2 * padY));
        const cx = Math.round(x - plateWidth / 2);
        const g = geometry;
        const bottom = Math.round(g.padBottom + g.base * (1 + g.zoomBump) + g.tooltipGap + bottomFill);
        const key = `1:${cx}:${w}:${h}:${bottom}:${name}`;
        if (key === lastTooltip) return;
        lastTooltip = key;
        send({ type: "tooltip", visible: true, cx: cx, w: w, h: h, bottom: bottom, name: name });
    }

    Magnifier {
        id: magnifier
        dock: dock
    }

    onGeometryChanged: Qt.callLater(publish)
    onTilesChanged: Qt.callLater(publish)
    onWindowHeightChanged: Qt.callLater(publish)
    onBottomFillChanged: Qt.callLater(publish)
    onLayoutReceivedChanged: Qt.callLater(publish)

    PanelWindow {
        id: panel
        anchors { left: true; right: true; bottom: true }
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Top
        // KWin types a layer surface by namespace: "dock" keeps it out of the
        // Overview heap, as the WebKit window.
        WlrLayershell.namespace: "dock"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        implicitHeight: dock.windowHeight
        color: "transparent"
        // Mapped once the plate is (setIconsStacked): same-layer surfaces stack
        // by map order, so the icons land above the plate.
        visible: dock.iconsStacked
        onWidthChanged: Qt.callLater(dock.publish)
        onVisibleChanged: if (visible) startup.start()

        // The input region the host would apply to its own window: centred on
        // the bottom (src/main.rs apply_input_region).
        mask: Region {
            x: Math.max(0, Math.floor((panel.width - dock.inputW) / 2))
            y: panel.height - dock.inputH
            width: dock.hidden ? 0 : dock.inputW
            height: dock.hidden ? 0 : dock.inputH
        }

        Item {
            id: content
            anchors.fill: parent
            opacity: dock.hidden ? 0 : 1
            readonly property real dpr: Window.window ? Window.window.devicePixelRatio : 1

            Repeater {
                model: dock.tiles
                delegate: DockTile {
                    required property var modelData
                    required property int index
                    group: modelData
                    geometry: dock.geometry
                    badgeSettings: dock.surfaceSettings.counter_badge || {}
                    fontFamily: dock.systemFont || Qt.application.font.family
                    dpr: content.dpr
                    boxWidth: dock.widths[index] || dock.geometry.base
                    zoom: magnifier.scales[index] || 1
                    settled: magnifier.settled
                    // Rest snap: the BASE box on whole device px, carried through
                    // the zoom unchanged (parity 14); the spread adds to it.
                    x: Math.round(dock.tileLeft(index) * content.dpr) / content.dpr + (magnifier.tx[index] || 0)
                    y: Math.round((content.height - dock.geometry.padBottom - dock.bottomFill - dock.geometry.base) * content.dpr) / content.dpr
                }
            }

            // The host's visibility logic (auto-hide, dodge, the ZPR-29 keep
            // zone) reads the pointer as the WebView's motion controller gave it.
            HoverHandler {
                id: hover
                // Qt re-delivers hover every frame while items move under a
                // still pointer; only a real move counts, or the frame loop
                // never stops and the pose never settles.
                property real lastX: NaN
                property real lastY: NaN
                onHoveredChanged: if (!hovered) {
                    lastX = NaN;
                    lastY = NaN;
                    dock.send({ type: "surfacepointer", inside: false });
                    magnifier.surfaceLeft();
                }
                onPointChanged: {
                    if (!hovered) return;
                    if (point.position.x === lastX && point.position.y === lastY) return;
                    lastX = point.position.x;
                    lastY = point.position.y;
                    dock.send({ type: "surfacepointer", inside: true, x: point.position.x, y: point.position.y });
                    magnifier.magnify(point.position.x);
                    rig.pointerMoved(point.position.x, point.position.y);
                }
            }
        }
    }

    // The page's startup messages, once the icons are on screen above the plate.
    Timer {
        id: startup
        interval: 50
        onTriggered: {
            if (dock.startupSent) return;
            dock.startupSent = true;
            dock.send({ type: "startupdone" });
            dock.send({ type: "startuprevealstarted" });
            dock.send({ type: "startuprevealdone" });
            dock.send({ type: "stackhelper", warm: dock.pins.some(p => p.kind === "folder") });
        }
    }

    RigAdapter {
        id: rig
        dock: dock
        panel: panel
        content: content
    }
}
