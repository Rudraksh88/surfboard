import QtQuick
import Quickshell
import Surfboard.Stacks.Native
import "controls"
import "sections"
import "lib/settings-baseline.mjs" as Baseline
import "lib/squircle.mjs" as Squircle

// The Settings window (docs/qml-dock-port.md, slice 7): an undecorated
// xdg-toplevel with the app id surfboard-settings-surface (the shell's
// QS_APP_ID; Better Blur blurs it), squircle click-through corners, our own
// frame, and the page's layout. Size: the host's remembered one fitted to the
// screen; only resizes begun from our frame are kept (zoom and maximize never
// replace the restore size).
FloatingWindow {
    id: window

    property Host host
    property string section: "appearance"
    property bool closing: false

    readonly property var config: host.snapshot ? host.snapshot.config : null
    readonly property var baseline: host.snapshot ? host.snapshot.baseline : null
    readonly property bool connected: config !== null && baseline !== null
    readonly property var changes: Baseline.changedSections(config, baseline)
    readonly property string dockMode: config && config.dock_mode ? config.dock_mode : "floating"
    readonly property var titles: ({
        appearance: "Appearance", layout: "Layout", behavior: "Behavior",
        previews: "Window previews", files: "Files and menus", stacks: "Stacks",
        advanced: "Advanced", presets: "Presets", updates: "Updates",
    })

    // settings_surface.rs
    readonly property int minWidth: 720
    readonly property int minHeight: 520
    readonly property size opening: {
        const number = (name, fallback) => {
            const parsed = parseInt(Quickshell.env(name));
            return Number.isFinite(parsed) ? parsed : fallback;
        };
        let w = Math.max(minWidth, Math.min(2400, number("SURFBOARD_SETTINGS_WIDTH", 900)));
        let h = Math.max(minHeight, Math.min(1600, number("SURFBOARD_SETTINGS_HEIGHT", 650)));
        // GDK never saw KWin's work area either: leave a placement margin and
        // let KWin constrain the rest
        const screen = Quickshell.screens.length > 0 ? Quickshell.screens[0] : null;
        if (screen) {
            w = Math.min(w, Math.max(minWidth, screen.width - 48));
            h = Math.min(h, Math.max(minHeight, screen.height - 80));
        }
        return Qt.size(w, h);
    }

    title: "Surfboard Settings"
    color: "transparent"
    surfaceFormat.opaque: false
    implicitWidth: opening.width
    implicitHeight: opening.height
    minimumSize: Qt.size(minWidth, minHeight)

    // Fully maximized or fullscreen, however KWin got there (its xdg state):
    // square, no outline, no resize frame, as Better Blur's radius override
    // already is. The zoom (vertical maximize) and tiles stay rounded.
    readonly property bool squared: maximized || fullscreen
    readonly property real cornerRadius: squared ? 0 : Style.windowRadius
    // The corners are the dock plate's squircle: Better Blur RX masks this
    // window's blur with the superellipse it matches to the plate's k (the
    // host's override row, src/main.rs update_dock_blur_overrides).
    readonly property real cornerK: {
        const plate = config && config.surfaces ? config.surfaces.plate : null;
        const k = plate ? Number(plate.k) : NaN;
        return Number.isFinite(k) ? Math.max(Squircle.CIRCLE_K, Math.min(0.95, k)) : 0.8;
    }

    // The squircle input mask: corners click through (a full rect when
    // square). Two straight bands and each corner's scanned rows
    // (lib/squircle.mjs), mirrored; a resize moves them, a new radius or k
    // makes them anew.
    mask: Region {
        regions: [maskAcross, maskDown].concat(window.cornerRegions)
    }
    property Region maskAcross: Region {
        x: window.cornerRadius
        width: window.width - 2 * window.cornerRadius
        height: window.height
    }
    property Region maskDown: Region {
        y: window.cornerRadius
        width: window.width
        height: window.height - 2 * window.cornerRadius
    }
    property var cornerRegions: []
    Instantiator {
        model: {
            const rows = Squircle.cornerSpans(window.cornerRadius, window.cornerK);
            const out = [];
            for (const corner of ["tl", "tr", "bl", "br"])
                for (const row of rows) out.push({ corner: corner, x: row.x, y: row.y, w: row.width, h: row.height });
            return out;
        }
        delegate: Region {
            required property var modelData
            readonly property bool east: modelData.corner === "tr" || modelData.corner === "br"
            readonly property bool south: modelData.corner === "bl" || modelData.corner === "br"
            x: east ? window.width - modelData.x - modelData.w : modelData.x
            y: south ? window.height - modelData.y - modelData.h : modelData.y
            width: modelData.w
            height: modelData.h
        }
        onObjectAdded: (index, object) => {
            const list = window.cornerRegions.slice();
            list.splice(index, 0, object);
            window.cornerRegions = list;
        }
        onObjectRemoved: (index, object) => {
            window.cornerRegions = window.cornerRegions.filter(region => region !== object);
        }
    }

    // user resizes: kept, and sent 300 ms after the last change
    property bool userResize: false
    property size kept: opening
    function capture() {
        if (maximized || fullscreen || width < minWidth || height < minHeight) return false;
        const changed = kept.width !== width || kept.height !== height;
        kept = Qt.size(width, height);
        return changed;
    }
    function sizeChanged() {
        Overlays.dismiss();
        shell.lights.unhover();
        if (userResize && capture()) saveSize.restart();
    }
    onWidthChanged: sizeChanged()
    onHeightChanged: sizeChanged()
    Timer {
        id: saveSize
        interval: 300
        onTriggered: {
            window.userResize = false;
            window.host.window({ size: [window.kept.width, window.kept.height] });
        }
    }

    // the page's own messages for the two settings outside the channels
    function setDockMode(mode) {
        if (mode !== dockMode) host.send({ type: "dockmode", mode: mode });
    }
    function setPreviewSingle(enabled) {
        if (enabled !== (config && config.thumb_single_window === true))
            host.send({ type: "setpreviewsingle", enabled: enabled });
    }
    function setRecentOverride(appId, enabled) {
        host.send({ type: "recentoverride", app_id: appId, enabled: enabled });
    }

    // The system clipboard (Quickshell's, a QClipboard). Wayland takes a
    // selection only from the focused window, which a click in Settings is;
    // reading it back says whether it landed.
    function copyText(text) {
        Quickshell.clipboardText = text;
        return Quickshell.clipboardText === text;
    }

    function zoom() {
        // KWin owns the vertical maximize and its restore geometry; the host
        // runs the script on this process
        userResize = false;
        host.window({ zoom: true });
    }
    function closeWindow() {
        if (closing) return;
        closing = true;
        saveSize.stop();
        if (userResize) capture();
        // the last kept size goes with the close, so a resize still inside
        // the coalescing window is not lost
        host.window({ size: [kept.width, kept.height] });
        host.window({ closing: true });
        Qt.quit();
    }
    function presentWindow() {
        minimized = false;
        if (shell.Window.window) shell.Window.window.requestActivate();
    }
    onClosed: closeWindow()
    Component.onCompleted: host.window({ opened: { width: opening.width, height: opening.height, mask: true } })

    Item {
        id: shell
        anchors.fill: parent
        focus: true

        readonly property alias lights: sidebar.lights
        // undecorated: set before the first map, once Quickshell attaches its
        // window (it is null at completion)
        readonly property var backing: shell.Window.window
        onBackingChanged: if (backing) backing.flags = backing.flags | Qt.FramelessWindowHint

        // The window decoration's drop shadow, which a frameless window goes
        // without: drawn by KWin, by the decoration's own recipe and settings,
        // round the squircle (docs/settings-window-shadow.md). None while
        // maximized or fullscreen, as square corners would show it.
        WindowShadow {
            target: shell.backing
            radius: Style.windowRadius
            cornerK: window.cornerK
            enabled: !window.squared
        }

        // Escape, the scroll keys from the sidebar or from nothing focused,
        // and `/` (outside a text field, which takes it as text) for search
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Escape) {
                event.accepted = true;
                Overlays.open ? Overlays.current.cancel() : window.closeWindow();
                return;
            }
            if (sidebar.searchKey(event)) return;
            pane.scrollKey(event);
        }
        // Ctrl+F from anywhere, text fields included
        Shortcut {
            sequences: [StandardKey.Find]
            enabled: !Overlays.open
            onActivated: sidebar.focusSearch()
        }

        // a press on nothing in particular takes focus from a typed field
        TapHandler {
            onPressedChanged: if (pressed) shell.forceActiveFocus()
        }

        SquircleShape {
            anchors.fill: parent
            radius: window.cornerRadius
            k: window.cornerK
            fillColor: Style.shellFill
        }

        Sidebar {
            id: sidebar
            width: Style.sidebarWidth
            height: parent.height
            radius: window.cornerRadius
            cornerK: window.cornerK
            glassLights: window.config !== null && window.config.surfaces.plate.outline_style === "glass"
            maximized: window.maximized
            selected: window.section
            changes: window.changes
            connected: window.host.snapshot !== null
            onSelect: section => window.section = section
            onOpenResult: entry => {
                window.section = entry.section;
                pane.showEntry(entry);
            }
            onCloseRequested: window.closeWindow()
            onMinimizeRequested: window.minimized = true
            onZoomRequested: window.zoom()
        }

        SectionPane {
            id: pane
            x: Style.sidebarWidth
            width: parent.width - x
            height: parent.height
            radius: window.cornerRadius
            cornerK: window.cornerK
            title: window.titles[window.section] || "Settings"
            connected: window.connected
            section: ({ appearance: appearance, layout: layoutPage, behavior: behaviorPage,
                        previews: previewsPage, files: filesPage, stacks: stacksPage,
                        advanced: advancedPage, presets: presetsPage, updates: updatesPage })[window.section] || notYet
        }

        // the double outline: a dark outer ring over a light inner hairline
        SquircleShape {
            visible: !window.squared
            anchors.fill: parent
            radius: Style.windowRadius
            k: window.cornerK
            strokeWidth: 2
            strokeColor: Qt.rgba(1, 1, 1, 0.14)
        }
        SquircleShape {
            visible: !window.squared
            anchors.fill: parent
            radius: Style.windowRadius
            k: window.cornerK
            strokeWidth: 1
            strokeColor: Qt.rgba(0, 0, 0, 0.55)
        }

        WindowFrame {
            anchors.fill: parent
            window: window
            resizable: !window.squared
            titleX: pane.x + pane.columnX
            titleWidth: pane.columnWidth
            onResizeStarted: window.userResize = true
            onZoom: window.zoom()
        }

        OverlayLayer {
            anchors.fill: parent
        }
        TooltipLayer {
            id: tips
            Component.onCompleted: Overlays.tips = tips
        }

        // last: its press catcher is the topmost item
        FocusKeeper {
            anchors.fill: parent
            fallback: shell
        }
    }

    Component {
        id: appearance
        AppearanceSection {
            surface: window.config.surfaces
            base: window.baseline.surfaces
            channel: window.host.surface
            behavior: window.config.behavior
            behaviorBaseline: window.baseline.behavior
            behaviorChannel: window.host.behavior
        }
    }
    Component {
        id: layoutPage
        LayoutSection {
            layout: window.config.layout
            base: window.baseline.layout
            channel: window.host.layout
        }
    }
    Component {
        id: behaviorPage
        BehaviorSection {
            behavior: window.config.behavior
            base: window.baseline.behavior
            channel: window.host.behavior
            dockMode: window.dockMode
            baselineDockMode: window.baseline.dock_mode
            onDockModeChosen: mode => window.setDockMode(mode)
        }
    }
    Component {
        id: previewsPage
        PreviewsSection {
            previews: window.config.window_previews
            base: window.baseline.window_previews
            basePlate: window.baseline.surfaces.plate
            channel: window.host.windowPreview
            single: window.config.thumb_single_window === true
            baselineSingle: window.baseline.thumb_single_window === true
            onSingleChosen: enabled => window.setPreviewSingle(enabled)
            onNavigate: target => window.section = target
        }
    }
    Component {
        id: filesPage
        FilesSection {
            recentFiles: window.config.recent_files
            menus: window.config.menus
            baseRecent: window.baseline.recent_files
            baseMenus: window.baseline.menus
            catalog: window.host.catalog
            channel: window.host.filesMenu
            onOverrideChosen: (appId, enabled) => window.setRecentOverride(appId, enabled)
        }
    }
    Component {
        id: stacksPage
        StacksSection {
            stacks: window.config.stacks
            base: window.baseline.stacks
            basePlate: window.baseline.surfaces.plate
            channel: window.host.stacks
        }
    }
    Component {
        id: advancedPage
        AdvancedSection {
            snapshot: window.host.snapshot
            runtime: window.host.runtimeStatus
            windowWidth: window.width
            windowHeight: window.height
            copyText: text => window.copyText(text)
            onSend: message => window.host.send(message)
        }
    }
    Component {
        id: presetsPage
        PresetsSection {
            presets: window.host.snapshot.presets || []
            presetsDir: window.host.snapshot.presets_dir || ""
            activePreset: typeof window.config.active_preset === "string" ? window.config.active_preset : null
            changed: window.changes.presets === true
            notice: window.host.presetNotice
            onSend: message => window.host.send(message)
        }
    }
    Component {
        id: updatesPage
        UpdatesSection {
            status: window.host.updatesStatus
            copyText: text => window.copyText(text)
            onSend: message => window.host.send(message)
        }
    }
    Component {
        id: notYet
        Item {
            height: 120
            UiText {
                anchors.centerIn: parent
                text: "Not in the QML Settings yet"
                color: Style.inkLo
            }
        }
    }
}
