// The QML dock surface (docs/qml-dock-port.md): the WebKit page's dock, driven
// by the host over the JSON channel (src/dock_qml.rs). The host calls the
// page's window.__dock entries by name; this answers them and posts the page's
// messages back. Tiles and their animations live in TileSet and Motion, input
// in Interaction, menus in Menus, the popup and stacks in Popups, the zoom in
// Magnifier, the hide/reveal slide in Visibility, the startup reveal in
// Startup.
import QtQuick
import Quickshell
import Quickshell.Wayland
import Surfboard.Stacks.Native
import "lib/dock-geometry.mjs" as Geometry
import "lib/keyframes.mjs" as Keyframes
import "lib/task-groups.mjs" as Groups

Scope {
    id: dock

    // Host state, as the page's entries receive it.
    property var pins: []
    property var tasks: []
    property var appMeta: ({})
    property var desktops: []
    // Running activities (src/activities.rs): { id, name, icon, current }.
    property var activities: []
    property var layoutSettings: ({})
    property var surfaceSettings: ({})
    property var behaviorSettings: ({})
    property string mode: "floating"
    // CSS system-ui as the GTK side resolves it: the family Pango loads for the
    // fontconfig alias, which the host sends (not GTK's font name).
    property string systemFont: ""
    // The surface's own art (the host's icon masters): app_icon, stack_arrow.
    property var assets: ({})
    property bool iconsStacked: false
    property bool layoutReceived: false
    // The row parked off screen (the page's dockHidden), and the startup
    // reveal over (startupDone): hover, the dots and row transitions wait.
    readonly property bool hidden: visibility.hidden
    readonly property bool startupDone: startup.done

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
    onTilesChanged: Qt.callLater(dock.applyTiles)
    function applyTiles() { tileSet.apply(tiles); }

    // The row as drawn: the canonical tiles plus those still animating out,
    // and an external drop's slot.
    readonly property var displayTiles: tileSet.displayTiles
    // Counted without the drop slot: a drag over the dock must not refit it.
    readonly property int separatorCount: tileSet.display.filter(t => t.kind === "separator").length
    readonly property real fitSize: layoutSettings.auto_fit_icons === false
        ? layoutSettings.icon_size
        : Geometry.fitIconSize(options, {
            iconCount: tileSet.display.length - separatorCount,
            separatorCount: separatorCount,
            availableWidth: dock.surfaceWidth
        })
    readonly property var geometry: Geometry.dockGeometry(Object.assign({}, options, { iconSize: fitSize }))
    // The surface is sized from the configured, unfitted icon size, so an
    // auto-fit change never resizes it (port requirement).
    readonly property var configured: Geometry.dockGeometry(options)
    readonly property real bottomFill: mode === "docked" ? 0 : geometry.marginBottom

    // Auto-fit eases (port fix): the drawn icon size follows the fitted one on
    // the row slide's curve, with the row, the plate and the input region; the
    // rasters stay at the fitted size and scale on the GPU meanwhile.
    property real shownBase: geometry.base
    Behavior on shownBase {
        enabled: dock.slideReady
        NumberAnimation { duration: 220; easing.type: Easing.Bezier; easing.bezierCurve: [0.22, 1, 0.36, 1, 1, 1] }
    }
    readonly property bool fitEasing: Math.abs(shownBase - geometry.base) > 1e-6
    // `geometry` at the drawn size: what layout and the zoom read.
    readonly property var layoutGeometry: fitEasing
        ? Object.assign({}, geometry, { base: shownBase, plateHeight: shownBase + geometry.padTop + geometry.padBottom })
        : geometry
    onShownBaseChanged: Qt.callLater(publish)
    // The plate across that ease: from the width shown before the change to
    // the fitted one, on the same progress. The row's edges move linearly in
    // it too (a new slot's jump is taken back by the row slide), so the two
    // stay together; streaming the eased row alone would pulse the plate by
    // the new slot's width.
    property real fitFromBase: NaN
    property real fitFromPlate: 0
    property real restPlateShown: 0
    property real lastFitBase: NaN
    readonly property real targetPlateWidth: displayTiles.reduce((sum, t) => sum + (t.kind === "separator" ? geometry.separatorWidth : geometry.base), 0)
        + Math.max(0, displayTiles.length - 1) * geometry.tileGap + 2 * geometry.padX
    readonly property real drawnPlateWidth: {
        if (!fitEasing || isNaN(fitFromBase) || geometry.base === fitFromBase) return plateWidth;
        const progress = Math.min(1, Math.max(0, (shownBase - fitFromBase) / (geometry.base - fitFromBase)));
        return fitFromPlate + (targetPlateWidth - fitFromPlate) * progress;
    }
    // The face over its BASE box (DockTile `face`): above 1 where the base is
    // not a whole number of device px, as the face rounds to the device grid
    // (61 at 1.5 is 91.5 device px, drawn 92). Across the ease it goes from the
    // ratio drawn before the change to the fitted size's on the same progress,
    // so the ease starts from the face as drawn, not half a device px off it.
    property real faceRatioFrom: 1
    function faceRatioOf(base) {
        const device = base * content.dpr;
        return device > 0 ? Math.round(device) / device : 1;
    }
    function easedFaceRatio(fromBase, fromRatio, toBase) {
        if (isNaN(fromBase) || toBase === fromBase) return faceRatioOf(toBase);
        const progress = Math.min(1, Math.max(0, (shownBase - fromBase) / (toBase - fromBase)));
        return fromRatio + (faceRatioOf(toBase) - fromRatio) * progress;
    }
    // The drawn face over the fitted one (DockTile `faceFit`); 1 at rest.
    readonly property real faceFit: fitEasing
        ? shownBase * easedFaceRatio(fitFromBase, faceRatioFrom, geometry.base) / (geometry.base * faceRatioOf(geometry.base))
        : 1
    onGeometryChanged: {
        Qt.callLater(structureChanged);
        if (geometry.base === lastFitBase) return;
        if (slideReady && !isNaN(lastFitBase)) {
            // The ratio drawn now, from the ease being replaced (if any).
            faceRatioFrom = Math.abs(shownBase - lastFitBase) > 1e-6
                ? easedFaceRatio(fitFromBase, faceRatioFrom, lastFitBase) : faceRatioOf(lastFitBase);
            fitFromBase = shownBase;
            fitFromPlate = restPlateShown;
        }
        lastFitBase = geometry.base;
    }

    // Rest row (App.svelte restRow): base widths, gaps, centred on the screen.
    readonly property var widths: displayTiles.map(t => t.kind === "separator" ? geometry.separatorWidth : layoutGeometry.base)
    readonly property real rowTotal: widths.reduce((sum, w) => sum + w, 0) + Math.max(0, displayTiles.length - 1) * geometry.tileGap
    readonly property real plateWidth: rowTotal + 2 * geometry.padX
    // On whole px at rest; unrounded while an auto-fit ease moves it every
    // frame, where whole-px steps made the row wobble a px back and forth.
    readonly property real rowCx: fitEasing ? (surfaceWidth - plateWidth) / 2 : Math.round((surfaceWidth - plateWidth) / 2)
    readonly property real plateHeight: layoutGeometry.plateHeight
    readonly property real inputHeight: plateHeight + bottomFill
    // The hover keep-zone height (App.svelte INPUT_HOVER_H).
    readonly property real inputHoverHeight: Math.max(inputHeight,
        bottomFill + geometry.padBottom + Math.ceil(layoutGeometry.base * (1 + geometry.zoomBump)) + 3)
    readonly property real envelopeHeight: geometry.plateHeight + Math.ceil(geometry.zoomBump * geometry.base)
    readonly property real tooltipAnchorBottom: Math.round(geometry.padBottom + geometry.base * (1 + geometry.zoomBump) + geometry.tooltipGap + bottomFill)
    // The window spans its screen. It maps above the plate, once the startup
    // reveal has sent the plate its width, and reports a placeholder width
    // until then: the screen's fits and places that first width as it shows.
    readonly property real surfaceWidth: panel.screen && panel.screen.width > 0 ? panel.screen.width : panel.width
    readonly property real panelWidth: surfaceWidth
    readonly property real panelHeight: panel.height
    // The input region last sent, which is also this surface's mask.
    property real inputW: 0
    property real inputH: 0
    readonly property real windowHeight: {
        const g = configured;
        const fill = mode === "docked" ? 0 : g.marginBottom;
        const tooltipH = 20 + 2 * ((surfaceSettings.tooltip || {}).padding_y || 6);
        const hover = g.plateHeight + Math.ceil(g.zoomBump * g.base) + tooltipH + g.tooltipGap + 8;
        const drag = 150 + g.padBottom + g.base / 2 + (g.base * 1.25) / 2 + 4;
        const bounce = g.padBottom + g.base + Math.ceil(hopAbove(Keyframes.launchNames(), g.base, 1 + g.zoomBump));
        return Math.ceil(Math.max(hover, drag, bounce)) + fill;
    }

    // Each tile's resting left edge in the row and its slot, by key, from one
    // snapshot of the row and its geometry. A delegate reading its slot and
    // the widths as two bindings could see the new slot with the old widths
    // mid-update and flip from the wrong place (an external drop's slot made
    // the icon after a separator run into it).
    readonly property var restLayout: {
        const g = layoutGeometry;
        const out = {};
        let left = g.padX;
        tileSet.row.tiles.forEach((tile, i) => {
            out[tileSet.keyOf(tile)] = { left: left, slot: i };
            left += (tile.kind === "separator" ? g.separatorWidth : g.base) + g.tileGap;
        });
        return out;
    }

    // A slot's left edge in the row (the row's left padding edge is 0).
    function slotLeft(index) {
        let x = geometry.padX;
        for (let i = 0; i < index; i++) x += widths[i] + geometry.tileGap;
        return x;
    }
    function tileLeft(index) { return rowCx + slotLeft(index); }
    // A tile's resting centre, from the screen centre (menus, popup, stack).
    function restCentre(index) {
        if (index < 0 || index >= widths.length) return 0;
        return slotLeft(index) - geometry.padX + widths[index] / 2 - rowTotal / 2;
    }
    // Insertion index among the pinned tiles for a surface x (App.svelte dropIndex).
    // Over the row without a drop slot, as the page measures it.
    function dropIndex(x) {
        const list = tileSet.display;
        const g = layoutGeometry;
        const bw = list.map(t => t.kind === "separator" ? g.separatorWidth : g.base);
        const total = bw.reduce((a, v) => a + v, 0) + Math.max(0, list.length - 1) * g.tileGap;
        const pinned = tileSet.pinnedCount();
        let index = 0;
        let left = -total / 2;
        for (let i = 0; i < pinned && i < list.length; i++) {
            if (surfaceWidth / 2 + left + bw[i] / 2 < x) index = i + 1;
            else break;
            left += bw[i] + g.tileGap;
        }
        return Math.max(0, Math.min(pinned, index));
    }

    // Row slide (parity 15f): the row eases to a new centre once startup is
    // done; startup itself snaps. `slideReady` arms once rowCx has held steady
    // for 300 ms, which the startup reveal waits for. A step of an auto-fit
    // ease is already a frame of motion and passes straight through; the rest
    // of a move slides (a tile entering or leaving, the whole-px rounding
    // leaving or returning round an ease). The ease's step is the drawn size's
    // change alone: a new row array mid-ease (the new window taking focus, a
    // title) is no move. Counted as one, that frame's step went into a fresh
    // slide that then ran out of step with the ease, and at capacity the end
    // icons, which an ease moves furthest, wobbled back and forth.
    property bool slideReady: false
    property real rowShift: 0
    readonly property real rowX: rowCx + rowShift
    property real lastRowCx: NaN
    property real lastRowBase: NaN
    NumberAnimation {
        id: rowSlide
        target: dock
        property: "rowShift"
        to: 0
        duration: 220
        easing.type: Easing.Bezier
        easing.bezierCurve: [0.22, 1, 0.36, 1, 1, 1]
    }
    onRowCxChanged: {
        // The centre moves by half the icons' change of width (rowCx).
        const icons = displayTiles.filter(t => t.kind !== "separator").length;
        const easeStep = isNaN(lastRowBase) ? 0 : -icons * (shownBase - lastRowBase) / 2;
        const slide = lastRowCx - rowCx + easeStep;
        if (slideReady && startup.done && !isNaN(lastRowCx) && Math.abs(slide) > 1e-6) {
            rowSlide.stop();
            rowShift += slide;
            rowSlide.start();
        }
        lastRowCx = rowCx;
        lastRowBase = shownBase;
        armSlide();
    }
    function armSlide() {
        if (!slideReady && surfaceWidth > 0) slideArm.restart();
    }
    Timer {
        id: slideArm
        interval: 300
        onTriggered: dock.slideReady = true
    }

    // --- host channel -----------------------------------------------------
    function send(message) {
        host.send({ msg: message });
        rig.traceOut(message);
    }

    Component {
        id: timerComponent
        Timer {}
    }
    // setTimeout for the shared libs and the session timers.
    function setTimer(fn, ms) {
        const timer = timerComponent.createObject(dock, { interval: Math.max(0, ms || 0) });
        timer.triggered.connect(() => {
            timer.destroy();
            fn();
        });
        timer.start();
        return timer;
    }
    function clearTimer(timer) {
        if (!timer) return;
        try {
            timer.stop();
            timer.destroy();
        } catch (e) {}
    }

    readonly property var entries: ({
        setPins: list => { dock.pins = list || []; popups.syncHelper(); },
        setTasks: list => { dock.tasks = list || []; },
        setAppMeta: meta => { dock.appMeta = Object.assign({}, dock.appMeta, meta || {}); },
        setDesktops: list => { dock.desktops = Array.isArray(list) ? list : []; },
        setActivities: list => { dock.activities = Array.isArray(list) ? list : []; },
        setPlayers: list => { menus.players = Array.isArray(list) ? list : []; },
        setPlaces: list => { menus.places = Array.isArray(list) ? list : []; },
        setLayoutSettings: settings => { dock.layoutSettings = settings || {}; dock.layoutReceived = true; },
        setSurfaceSettings: settings => { dock.surfaceSettings = settings || {}; },
        setBehaviorSettings: settings => { dock.behaviorSettings = settings || {}; },
        setRecentFilesConfig: config => menus.setRecentFilesConfig(config),
        setMenuSettings: settings => menus.setMenuSettings(settings),
        setStackDefaults: defaults => menus.setStackDefaults(defaults),
        recentFilesResult: (requestId, appId, items) => { menus.recentRequests.resolve(requestId, appId, items); },
        menuResult: (id, token) => menus.run(id, token),
        menuZone: (zone, token) => menus.onZone(zone, token),
        thumbEvent: e => popups.onEvent(e),
        setThumbsConfig: c => popups.setConfig(c),
        stackState: state => popups.stackState(state || {}),
        // Drop landing is slice 4; the already-pinned flash is here.
        dropResult: (added, already) => tileSet.dropResult(added, already),
        pinResult: already => { if (Array.isArray(already)) already.forEach(id => tileSet.flashPinned(id)); },
        launchEnded: appId => tileSet.launchEnded(appId),
        setMode: mode => dock.applyDockMode(mode),
        setIconsStacked: () => { dock.iconsStacked = true; },
        restackIcons: () => iconRestack.remap(),
        setVisibilityState: (hidden, generation) => visibility.setState(hidden, generation),
        startVisibilityReveal: (generation, x, y) => visibility.startReveal(generation, x, y),
        setRevealDebug: on => { visibility.revealDebug = Boolean(on); startup.revealDebug = Boolean(on); },
        startupRescue: reason => startup.hostRescue(String(reason || "")),
        setSlideStall: ms => { visibility.stallMs = Math.max(0, Math.trunc(Number(ms) || 0)); },
        setSystemFont: font => { dock.systemFont = (font && font.family) || ""; },
        setDockAssets: assets => { dock.assets = assets || {}; },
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

    // ZPR-9: the float mode. The menu's switch tells the host, which persists
    // it and moves the plate; the host's restore is geometry only.
    function setDockMode(m) {
        if ((m !== "floating" && m !== "docked") || m === mode) return;
        mode = m;
        lastInput = "";
        send({ type: "dockmode", mode: m });
    }
    function applyDockMode(m) {
        if ((m !== "floating" && m !== "docked") || m === mode) return;
        mode = m;
        lastInput = "";
    }
    function primary(g) { interaction.primary(g); }

    // --- streams to the host (deduped like the page) ------------------------
    property string lastLayout: ""
    property string lastPlate: ""
    // The parity rig's per-frame recorder (RigAdapter `frames_start`): each
    // tile's drawn centre and size as shown.
    // Each tile's slot flip in flight, by tile key (the zoom reads the row
    // where it is drawn).
    function tileFlips() {
        const out = {};
        for (let i = 0; i < tileRepeater.count; i++) {
            const item = tileRepeater.itemAt(i);
            if (item && item.flip !== 0) out[item.tileKey] = item.flip;
        }
        return out;
    }
    function rigPoses() {
        const out = [];
        for (let i = 0; i < tileRepeater.count; i++) {
            const item = tileRepeater.itemAt(i);
            if (!item) continue;
            const enter = item.enterPose && item.enterPose.transform ? item.enterPose.transform.sx : 1;
            out.push({ k: item.tileKey, s: item.slot, cx: item.x + item.width / 2, z: item.zoom,
                       w: item.width, e: enter, x: Boolean(item.group.exiting) });
        }
        return out;
    }
    property string lastInput: ""
    property string lastMinGeom: ""
    // `restPlate`: the zoom's teardown, which sends the resting plate even
    // before the startup reveal does (App.svelte resetZoomState).
    function publish(restPlate) {
        if (!layoutReceived || surfaceWidth <= 0) return;
        const g = geometry;
        const zone = Geometry.dockExclusiveZone({
            restingHeight: g.plateHeight,
            bottomFill: bottomFill,
            floatingMargin: g.marginBottom,
            topClearance: g.reservedTopClearance
        });
        const layout = { type: "layout", w: Math.round(surfaceWidth), h: windowHeight, zone: zone, margin: g.marginBottom };
        const layoutKey = `${layout.w}:${layout.h}:${zone}:${layout.margin}`;
        if (layoutKey !== lastLayout) { lastLayout = layoutKey; lastInput = ""; send(layout); }
        armSlide();
        // While hovering the frame loop owns the plate and input streams. A
        // frame of an auto-fit ease goes out as-is (snap), like a zoom frame.
        // A drag holds the whole window as input from the lift until the
        // follower has landed (leaving the pill mid-landing must not read as
        // a leave).
        if (!zoomFrozen() && (magnifier.hoverActive || magnifier.magnifying)) {
            magnifier.schedule(true);
        } else {
            // The plate waits for the startup reveal's resting width.
            if (startup.done || startup.plateShown || restPlate === true) sendPlate(drawnPlateWidth, fitEasing);
            if (drag.active) sendInput(panel.width, panel.height);
            else sendInput(drawnPlateWidth, inputHeight);
            restPlateShown = drawnPlateWidth;
        }
        if (fitEasing || drag.active) return;
        // Minimize targets, in the host's anchor surface (256 = ANCHOR_H, src/wl.rs).
        const rects = [];
        displayTiles.forEach((tile, i) => {
            for (const w of tile.windows || []) {
                rects.push({ uuid: w.uuid, x: Math.round(surfaceWidth / 2 + restCentre(i) - g.base / 2),
                             y: 256 - bottomFill - g.padBottom - g.base, w: g.base, h: g.base });
            }
        });
        const minGeom = JSON.stringify(rects);
        if (minGeom !== lastMinGeom) { lastMinGeom = minGeom; send({ type: "mingeom", rects: rects }); }
    }
    // The popup's spec follows the row's structure, not the zoom.
    function structureChanged() {
        publish();
        popups.refresh();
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

    // --- tooltip (parity 5c): the native helper draws it; Tooltip measures -
    function setTooltip(index, x) { tooltip.set(index, x); }
    // Also on any change of what may cover the band: the popup, a stack, a menu.
    function refreshTooltip() { tooltip.refresh(); }

    // Live icon centres from the screen centre, per tile key, set every hover
    // frame: the arrows of the popup, the menu and a stack follow them.
    property var visualOffsets: ({})
    function hoverFrame(offsets, nearest) {
        visualOffsets = offsets;
        popups.syncArrow();
        menus.syncArrow();
        popups.syncStackAnchor();
        popups.noteHover(nearest >= 0 ? displayTiles[nearest] : null);
    }

    function hoverLost() { popups.noteHover(null); }
    // A drag holds the row's arrangement; drags and drops freeze the zoom.
    function dragHeld() { return drag.active; }
    function zoomFrozen() { return drag.active || externalDrop.active || tileSet.dropSettling; }
    // How far above a tile's resting BASE box a launch hop of `names` reaches
    // at icon scale `scale`, read from the keyframes (lib/keyframes.mjs), plus
    // what a launching tile draws above its face.
    function hopAbove(names, base, scale) {
        return Keyframes.hopAbove(names, base, scale, Geometry.launchBounceRise(scale)) + launchBleed;
    }
    // Drawn above a launching tile's face: nothing today. Icon shadows' upward
    // reach goes here once they are drawn (a launching tile has no badge).
    readonly property real launchBleed: 0
    // The hops a slide must clear: those playing now and the one a launch
    // would start.
    function hopNames() {
        const names = motion.names("bounce");
        const next = tileSet.bounceName();
        if (names.indexOf(next) < 0) names.push(next);
        return names;
    }

    // Every tile's raster decoded (the startup reveal's decode wait).
    function iconsDecoded() {
        for (let i = 0; i < tileRepeater.count; i++) {
            const item = tileRepeater.itemAt(i);
            if (item && !item.iconSettled) return false;
        }
        return true;
    }
    function dropLanded(x) { magnifier.dropLanded(x); }
    function keyOf(g) { return tileSet.keyOf(g); }

    // requestAnimationFrame for the modules.
    readonly property alias frameQueue: queue
    FrameQueue {
        id: queue
    }
    Magnifier {
        id: magnifier
        dock: dock
    }
    Visibility {
        id: visibility
        dock: dock
        magnifier: magnifier
        popups: popups
    }
    Startup {
        id: startup
        dock: dock
        tileSet: tileSet
        motion: motion
        magnifier: magnifier
        visibility: visibility
    }
    Tooltip {
        id: tooltip
        dock: dock
        magnifier: magnifier
        popups: popups
        menus: menus
    }
    Motion {
        id: motion
    }
    TileSet {
        id: tileSet
        dock: dock
        motion: motion
    }
    Menus {
        id: menus
        dock: dock
        tileSet: tileSet
        popups: popups
    }
    Popups {
        id: popups
        dock: dock
        tileSet: tileSet
        menus: menus
    }
    Reorder {
        id: drag
        dock: dock
        tileSet: tileSet
        magnifier: magnifier
        popups: popups
        motion: motion
    }
    Interaction {
        id: interaction
        dock: dock
        tileSet: tileSet
        menus: menus
        popups: popups
        magnifier: magnifier
        drag: drag
        tiles: content
    }
    // A lost window (output gone) and re-maps over the plate (IconRestack.qml).
    IconRestack {
        id: iconRestack
        dock: dock
        window: panel
        magnifier: magnifier
        interaction: interaction
    }

    onDisplayTilesChanged: Qt.callLater(structureChanged)
    onSurfaceWidthChanged: Qt.callLater(publish)
    // The page's startup effect re-runs on the row, slideReady and dockHidden.
    onSlideReadyChanged: Qt.callLater(startup.evaluate)
    onHiddenChanged: Qt.callLater(startup.evaluate)
    Connections {
        target: tileSet
        function onDisplayChanged() { Qt.callLater(startup.evaluate); }
        function onReadyChanged() { Qt.callLater(startup.evaluate); }
    }
    // The stacks helper warms once the startup choreography is over.
    onStartupDoneChanged: if (startupDone) popups.syncHelper()
    onWindowHeightChanged: Qt.callLater(publish)
    onBottomFillChanged: Qt.callLater(structureChanged)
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
        // by map order, so the icons land above the plate. A re-map passes
        // through hidden (restackIcons).
        visible: dock.iconsStacked && !iconRestack.remapping
        onVisibleChanged: iconRestack.visibleChanged()
        onWidthChanged: Qt.callLater(dock.publish)

        // The input rect the host reads as the dock's silhouette: centred on
        // the bottom (src/main.rs inside_silhouette).
        mask: Region {
            x: Math.max(0, Math.floor((panel.width - dock.inputW) / 2))
            y: panel.height - dock.inputH
            width: visibility.inputGated ? 0 : dock.inputW
            height: visibility.inputGated ? 0 : dock.inputH
        }

        // Icon glass (docs/dock-icon-glass.md): the compositor blurs behind
        // the row and Better Blur DX's alpha pass shapes that blur by the
        // icons' own alpha, so translucent art (the Trash, the stack's close
        // arrow) frosts what is behind it, edge for edge. The shape goes out
        // under "<executable>@dock" (capability surface-key-dock): the stacks
        // are the same executable and publish their own threshold. Without
        // that published shape the effect would fall back to the stacks'
        // shape or its silhouette mode, so no shape means no blur request.
        // Only the region's bounding box is blurred: the row's width (the
        // whole window during a drag) with room for badges, full height for
        // zoom and bounce. SURFBOARD_DOCK_ICON_GLASS=0 switches it off.
        // While a drag's lift shadow shows, the whole row goes without glass:
        // by alpha alone the shadow reads as glass and frosts the backdrop
        // around the dragged icon.
        readonly property bool iconGlass: Quickshell.env("SURFBOARD_DOCK_ICON_GLASS") !== "0"
        BackgroundEffect.blurRegion: !iconGlass || !iconGlassShape.published || visibility.hidden || dock.inputW <= 0
            || dragFollower.shadowShown ? null : iconGlassRegion
        BlurShape {
            id: iconGlassShape
            // Set from the executable name once created (below).
            property bool keyed: false
            // Full blur from this alpha up: under the faintest glass we ship
            // (the close arrow's fill bottoms out at 0.14), with room for
            // 8-bit rounding and resampled edges. Fainter pixels (baked icon
            // shadows, the active dot's glow) get alpha / T of it.
            threshold: 0.12
            requiredCapability: "surface-key-dock"
            exactRegion: true
            enabled: keyed && panel.iconGlass
            Component.onCompleted: {
                appId = appId + "@dock";
                keyed = true;
            }
            onStateChanged: console.log("Dock icon glass:", status)
        }
        // Adaptive dots (docs/adaptive-dots.md): the effect reads the blurred
        // backdrop behind this window (the plate and what is behind it) along
        // the dot row whenever it re-blurs the dock, and signals only when it
        // changes; the dots and separator turn plus-darker over light ones.
        // The strip spans the window (bins beyond the blur region read -1),
        // so the row's width and zoom never move it.
        BackdropProbe {
            id: backdropProbe
            appId: iconGlassShape.appId
            requiredCapability: "surface-key-dock"
            enabled: iconGlassShape.keyed && panel.iconGlass
            readonly property real dotSize: dock.geometry.indicatorSize
            rect: Qt.rect(0, panel.height - dock.bottomFill - dock.geometry.indicatorBottomOffset - dotSize,
                          panel.width, dotSize)
            bins: Math.min(512, Math.ceil(panel.width / 8))
            onStateChanged: console.log("Dock backdrop probe:", status)
        }
        Region {
            id: iconGlassRegion
            x: Math.max(0, Math.floor((panel.width - dock.inputW) / 2) - 8)
            y: 0
            width: Math.min(panel.width, dock.inputW + 16)
            height: panel.height
            // A hole round each badge's shadows (DockTile.badgeHole): black
            // and soft, by alpha alone they read as glass; the effect
            // composites holes keyed, so they get none and translucent art
            // under them keeps its own. Only once the effect keeps this
            // region's holes (exact-region): an older one widens the region,
            // and would re-blur every frame they move.
            regions: iconGlassShape.regionExact ? panel.badgeHoles : []
        }
        // Every tile's hole region, kept with the tiles; a removed tile's
        // leaves before it is destroyed.
        property var badgeHoles: []
        function syncBadgeHoles(removed) {
            const holes = [];
            for (let i = 0; i < tileRepeater.count; i++) {
                const tile = tileRepeater.itemAt(i);
                if (tile && tile !== removed) holes.push(tile.badgeHoleRegion);
            }
            badgeHoles = holes;
        }

        Item {
            id: content
            anchors.fill: parent
            readonly property real dpr: Window.window ? Window.window.devicePixelRatio : 1
            focus: true
            Keys.onEscapePressed: event => { event.accepted = interaction.escapePressed(); }

            // The tile index under a surface point (later tiles paint on top).
            function hitAt(x, y) {
                for (let i = tileRepeater.count - 1; i >= 0; i--) {
                    const item = tileRepeater.itemAt(i);
                    if (item && item.slot >= 0 && item.hit(x, y)) return item.slot;
                }
                return -1;
            }

            // The row's slide (parity 17a): parked below the edge while
            // hidden, else the ramp's offset. Input coordinates stay the
            // surface's; tile positions are in this item's untransformed ones.
            Item {
                anchors.fill: parent
                transform: Translate { y: visibility.offset }

                Repeater {
                    id: tileRepeater
                    model: tileSet.model
                    onItemAdded: panel.syncBadgeHoles(null)
                    onItemRemoved: (index, item) => panel.syncBadgeHoles(item)
                    delegate: DockTile {
                        id: tileItem
                        required property string tileKey
                        // Slot, group and box width each read the one `row` in a
                        // single binding. Read as `slots` then `displayTiles[slot]`,
                        // a row change showed every tile right of it its
                        // neighbour's group for a binding pass. A tile shown the
                        // separator, or past the row's end, lost its icon and drew
                        // nothing until the reload: the end icons flashed on an
                        // unpin.
                        readonly property int slot: { const i = tileSet.row.slots[tileKey]; return i === undefined ? -1 : i; }
                        readonly property var rest: dock.restLayout[tileKey] || null
                        readonly property real restLeft: rest ? rest.left : 0
                        // Flip (parity 15f): a kept tile whose slot moved eases from
                        // where it was, 180 ms cubicOut.
                        property real flip: 0
                        property real lastRestLeft: NaN
                        NumberAnimation {
                            id: flipAnimation
                            target: tileItem
                            property: "flip"
                            to: 0
                            duration: 180
                            easing.type: Easing.OutCubic
                        }
                        property int lastSlot: -1
                        onRestChanged: {
                            if (!rest) return;
                            // Only a move to another slot flips (not a geometry
                            // change), and not mid-drag: the dragged row hands over
                            // without one.
                            if (!isNaN(lastRestLeft) && startup.done && !drag.active && rest.slot !== lastSlot && lastSlot >= 0) {
                                flipAnimation.stop();
                                flip = flip + lastRestLeft - rest.left;
                                flipAnimation.start();
                            }
                            lastRestLeft = rest.left;
                            lastSlot = rest.slot;
                        }
                        Component.onCompleted: {
                            if (!rest) return;
                            lastRestLeft = rest.left;
                            lastSlot = rest.slot;
                        }
                        group: {
                            const row = tileSet.row;
                            const i = row.slots[tileKey];
                            return (i === undefined ? null : row.tiles[i]) || ({ kind: "app", windows: [] });
                        }
                        geometry: dock.geometry
                        fit: dock.layoutGeometry.base / dock.geometry.base
                        faceFit: dock.faceFit
                        badgeSettings: dock.surfaceSettings.counter_badge || {}
                        fontFamily: dock.systemFont || Qt.application.font.family
                        dpr: content.dpr
                        boxWidth: group.kind === "separator" ? dock.geometry.separatorWidth : dock.layoutGeometry.base
                        zoom: magnifier.zoomOf(tileKey)
                        // Exact stare rasters wait for a slide to end, as
                        // the page's refine does (parity 14).
                        settled: magnifier.settled && !visibility.sliding && !visibility.hidden
                        pressed: tileSet.pressedKey !== "" && tileSet.pressedKey === tileKey
                        held: !startup.done && !startup.reveal
                        startupDone: startup.done
                        track: visibility.bounceOffset
                        slide: visibility.offset
                        dragging: drag.dragKey === tileKey
                        // The separator a dock menu was opened on, while it is open.
                        lit: group.kind === "separator" && menus.menu !== null && menus.menu.sepId === group.id
                        dropMark: externalDrop.active
                        stackClose: group.kind === "folder" && popups.stackPin === group.id
                        probe: backdropProbe
                        arrowSource: dock.assets.stack_arrow || ""
                        pose: motion.active(tileKey)
                            ? (motion.tick, motion.pose(tileKey, { rise: Geometry.launchBounceRise(zoom), size: dock.geometry.base * zoom }))
                            : null
                        // Rest snap: the face on whole device px, carried through
                        // the zoom, the row slide and a flip unchanged (parity 14);
                        // the spread adds to it. The face is the BASE box unless the
                        // base is not a whole number of device px (an odd fitted
                        // size at 1.5): then the face rounds up and overhangs the
                        // box by half a device px, and its left edge and bottom
                        // snap, not the box's.
                        readonly property real restX: dock.rowCx + restLeft
                        readonly property real faceInset: group.kind === "separator" ? 0 : (dock.geometry.base - face) / 2
                        // The spread and a drag's neighbour shift, eased 110 ms
                        // ease-out except while the zoom drives the spread per frame
                        // or a release hands the shifted row over (the page's .icon
                        // transition): a drag's abrupt rest snaps the icons' size
                        // and eases their positions.
                        property real shift: magnifier.shiftOf(tileKey, slot) + drag.shiftFor(slot, tileKey)
                        Behavior on shift {
                            enabled: !magnifier.magnifying && !drag.handoff
                            NumberAnimation { duration: 110; easing.type: Easing.Bezier; easing.bezierCurve: [0, 0, 0.58, 1, 1, 1] }
                        }
                        // No device snap while an auto-fit ease moves the rest
                        // box every frame (it stepped the icons by a device px).
                        x: dock.rowX + restLeft + flip + shift
                            + (dock.fitEasing ? 0 : Math.round((restX + faceInset) * content.dpr) / content.dpr - restX - faceInset)
                        y: Math.round((content.height - dock.geometry.padBottom - dock.bottomFill) * content.dpr) / content.dpr
                            - dock.layoutGeometry.base
                    }
                }
            }

            // The host's visibility logic (auto-hide, dodge, the ZPR-29 keep
            // zone) reads the pointer from these reports (`surfacepointer`).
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
                    interaction.left();
                }
                onPointChanged: if (hovered) dock.pointerAt(point.position.x, point.position.y)
            }

            ExternalDrop {
                id: externalDrop
                anchors.fill: parent
                dock: dock
                tileSet: tileSet
                magnifier: magnifier
                popups: popups
            }

            DragFollower {
                id: dragFollower
                drag: drag
                dock: dock
                dpr: content.dpr
            }

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
                // Moves while a button is held (hover is the handler's): a drag's.
                onPositionChanged: mouse => {
                    drag.move(mouse.x, mouse.y);
                    dock.pointerAt(mouse.x, mouse.y);
                }
                onPressed: mouse => {
                    rig.pointerEvent("pointerdown", mouse.x, mouse.y);
                    interaction.pressed(mouse.x, mouse.y, mouse.button);
                }
                onReleased: mouse => {
                    rig.pointerEvent("pointerup", mouse.x, mouse.y);
                    interaction.released(mouse.x, mouse.y);
                }
                onClicked: mouse => interaction.clicked(mouse.x, mouse.y, mouse.button, mouse.modifiers)
                onCanceled: interaction.left()
                // In the page's deltaY units, with Qt's sign reversed. A wheel
                // notch is 120 in Qt and 40 in WebKitGTK (one line step); a
                // continuous axis (touchpad) value v is 12·v in Qt and 2.5·v
                // in WebKitGTK (measured with the rig's fake axis input).
                onWheel: wheel => {
                    rig.wheelEvent(wheel.x, wheel.y, wheel.angleDelta.y, wheel.pixelDelta.y);
                    const continuous = wheel.pixelDelta.y !== 0 || wheel.phase !== Qt.NoScrollPhase;
                    interaction.wheel(wheel.x, wheel.y, -wheel.angleDelta.y / (continuous ? 4.8 : 3));
                    wheel.accepted = true;
                }
            }
        }
    }

    function pointerAt(x, y) {
        if (x === hover.lastX && y === hover.lastY) return;
        hover.lastX = x;
        hover.lastY = y;
        send({ type: "surfacepointer", inside: true, x: x, y: y });
        magnifier.magnify(x);
        rig.pointerMoved(x, y);
    }

    RigAdapter {
        id: rig
        dock: dock
        panel: panel
        content: content
        motion: motion
        tileSet: tileSet
        magnifier: magnifier
    }
}
