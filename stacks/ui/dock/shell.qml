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
        startVisibilityReveal: generation => dock.startReveal(generation)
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
    function startReveal(generation) {
        dock.hidden = false;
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
        const plate = { type: "plate", w: Math.max(1, Math.round(plateWidth)), h: Math.max(1, Math.round(plateHeight)), snap: false };
        const plateKey = `${plate.w}:${plate.h}`;
        if (plateKey !== lastPlate) { lastPlate = plateKey; send(plate); }
        const input = { type: "input", w: Math.max(1, Math.ceil(plateWidth)), h: Math.max(1, Math.round(inputHeight)) };
        const inputKey = `${input.w}:${input.h}`;
        if (inputKey !== lastInput) { lastInput = inputKey; send(input); }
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

        mask: Region {
            x: Math.floor((panel.width - Math.ceil(dock.plateWidth)) / 2)
            y: panel.height - Math.round(dock.inputHeight)
            width: dock.hidden ? 0 : Math.ceil(dock.plateWidth)
            height: dock.hidden ? 0 : Math.round(dock.inputHeight)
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
                    dpr: content.dpr
                    boxWidth: dock.widths[index] || dock.geometry.base
                    // Rest snap: the BASE box on whole device px.
                    x: Math.round(dock.tileLeft(index) * content.dpr) / content.dpr
                    y: Math.round((content.height - dock.geometry.padBottom - dock.bottomFill - dock.geometry.base) * content.dpr) / content.dpr
                }
            }

            // The host's visibility logic (auto-hide, dodge, the ZPR-29 keep
            // zone) reads the pointer as the WebView's motion controller gave it.
            HoverHandler {
                id: hover
                onHoveredChanged: if (!hovered) dock.send({ type: "surfacepointer", inside: false });
                onPointChanged: {
                    if (!hovered) return;
                    dock.send({ type: "surfacepointer", inside: true, x: point.position.x, y: point.position.y });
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
