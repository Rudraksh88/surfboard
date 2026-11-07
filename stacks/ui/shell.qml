//@ pragma UseQApplication
//@ pragma RespectSystemStyle
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Surfboard.Stacks.Native
import "surfaces"
import "." as StackViews
import "FanLayout.js" as FanLayout

Scope {
    id: app
    property bool grid: Quickshell.env("SURFBOARD_STACK_VIEW") === "grid"
    property real progress: 0
    property bool closing: false
    readonly property bool hosted: Quickshell.env("SURFBOARD_STACK_HOST") === "1"
    property bool hostGone: false
    property string token: ""
    // The pin's custom name, for the Grid's title (empty: the folder's name),
    // and the file manager Open in File Manager launches, for the Fan's
    // overflow pill. Both come with each opening.
    property string title: ""
    property string fileManager: ""
    property string outputName: ""
    property var pendingOpen: null
    // Preparing a fresh helper for the next opening (op "warm"): the last
    // folder's selection, delegates and decoded previews, with no window.
    property bool warming: false
    // Grid rows the window is sized for, fixed at each opening's first
    // selection so filtering never resizes the surface.
    property int gridRows: 1
    property bool gridSized: false
    Component.onCompleted: {
        // No live reload: a package upgrade replacing these files under the
        // resident helper reloaded it and crashed quickshell 0.3.0 (its file
        // watcher). QuickshellSettings.watchFiles does not stop that reload.
        Quickshell.watchFiles = false;
        if (hosted) host.send({event: "ready"});
    }
    // Small UI state that outlives the helper: the Grid subtitle mode. The
    // launcher passes the file (under XDG_STATE_HOME); without one nothing
    // is read or written.
    FileView {
        id: stateFile
        path: Quickshell.env("SURFBOARD_STACK_STATE")
        blockLoading: true
        printErrors: false
        onAdapterUpdated: if (path) writeAdapter()
        JsonAdapter {
            id: savedState
            property int gridSubtitle: 0
        }
    }
    HostChannel {
        id: host
        onReceived: message => app.receive(message)
        onDisconnected: {
            app.hostGone = true;
            app.pendingOpen = null;
            app.close();
            if (!panel.visible && !fileActions.dragging) fileActions.finishPopup();
        }
    }
    // Errors go to the dock, which posts them as notifications.
    function notify(summary, body) {
        if (hosted) host.send({event: "notify", summary: summary, body: body});
        else console.warn(summary + ":", body);
    }
    // The dock watches a launcher's processes for an app that quits at once.
    function launched(name, pids) {
        if (hosted) host.send({event: "launched", name: name, pids: pids});
    }
    function report(event) {
        const message = {event: event, token: token, view: grid ? "grid" : "fan",
            limit: source.limit, items: source.model.count};
        if (event === "opened" || event === "shown") message.zone = zone();
        host.send(message);
    }
    // Horizontal span this stack occupies in the dock's tooltip band, relative
    // to the anchor x the host sent, so the dock hides only colliding tooltips.
    // Grid fills its panel; Fan uses its bottom row, or its whole panel until
    // the selection arrives.
    function zone() {
        const row = grid ? null : fan.bottomRowExtent();
        const left = panel.margins.left + (row ? row[0] : 0);
        const right = panel.margins.left + (row ? row[1] : panel.width);
        return [left - panel.pinX, right - panel.pinX];
    }
    // The host sends the style with an opening only when it changed. Apply
    // it on receipt, before an opening can wait or be replaced, so a later
    // opening without one never misses it. Settings change only while no
    // stack is open (Settings has keyboard focus), so nothing visible restyles.
    function applyStyle(style) {
        if (style.tooltip) TooltipStyle.settings = style.tooltip;
        if (style.plate) PlateStyle.settings = style.plate;
        if (style.grid) GridStyle.settings = style.grid;
        if (style.thumbnails) ThumbnailStyle.settings = style.thumbnails;
        if (style.video) ThumbnailStyle.video = style.video;
        if (style.fan) FanStyle.settings = style.fan;
        if (style.cache) ThumbnailStyle.cache = style.cache;
    }
    function receive(message) {
        if (hostGone) return;
        if ((message.op === "open" || message.op === "warm") && message.style) applyStyle(message.style);
        if (message.op === "warm") { warm(message); return; }
        if (message.op === "close") {
            pendingOpen = null;
            token = message.token || token;
            if (closing && !panel.visible) hidden();
            else close();
            return;
        }
        if (message.op === "anchor") {
            // The folder tile's live centre moves only the Grid's pointer; the
            // panel stays at its resting anchor. An opening still waiting for
            // the old surface to unmap keeps its latest position.
            const x = Number(message.x);
            if (!Number.isFinite(x) || !message.token) return;
            if (pendingOpen && pendingOpen.token === message.token) pendingOpen.arrow = x;
            else if (message.token === token && !closing) arrowAnchor = x;
            return;
        }
        if (message.op !== "open" || !message.token || !message.folder) return;
        if (fileActions.interacting) { pendingOpen = message; return; }
        const screen = Quickshell.screens.find(s => s.name === message.screen);
        if (!screen) {
            pendingOpen = null;
            token = message.token;
            close();
            host.send({event: "unavailable", token: message.token});
            return;
        }
        const nextGrid = message.view === "grid";
        // Transfer output/folder/view only after the old surface's zero-alpha commit.
        // Reopening during a focus-loss dismissal waits for that unmap too: KWin
        // returns keyboard focus to a layer surface only when it maps, and a
        // reversed but unfocused stack could no longer be dismissed from outside.
        // Arrow and Escape closes keep focus, so those still reverse in place.
        const unfocusedReversal = closing && !content.Window.active;
        if (panel.visible && (unfocusedReversal || outputName !== message.screen
                || source.folder !== message.folder || grid !== nextGrid)) {
            pendingOpen = message;
            close();
            return;
        }
        pendingOpen = null;
        token = message.token;
        finalFrame.cancel();
        closing = false;
        adopt(message, screen);
        motion.to = 1;
        if (panel.visible) { motion.restart(); focusView(); }
        report("opened");
    }
    // The folder, view and placement an opening (or a warm-up) brings, then
    // its selection. Shared so a warm-up prepares exactly what the opening
    // that follows will ask for: the Grid keeps rows, delegates and decoded
    // previews between openings of one folder (FolderSource.applySelection,
    // previews decoded at outputScale).
    function adopt(message, screen) {
        warming = false;
        outputName = message.screen;
        panel.screen = screen;
        requestedX = Math.max(0, Math.min(screen.width, Number(message.x)));
        arrowAnchor = typeof message.arrow === "number" ? message.arrow : -1;
        bottomMargin = Math.max(0, Math.min(screen.height - 80, Number(message.bottom)));
        outputScale = Number(message.scale) > 0 ? Number(message.scale) : 0;
        // Reset search before refreshing; clearing its text emits filterChanged.
        source.cancel();
        gridView.resetSession();
        filterDelay.stop();
        if (!panel.visible) gridSized = false;
        grid = message.view === "grid";
        requestedLimit = Math.max(1, Math.min(50, Math.floor(Number(message.limit) || (grid ? 50 : 8))));
        source.sort = sorts.includes(message.sort) ? message.sort : "modified";
        source.reversed = message.reversed === true;
        source.folder = message.folder;
        title = typeof message.title === "string" ? message.title : "";
        fileManager = typeof message.file_manager === "string" ? message.file_manager : "";
        source.query = "";
        source.refresh();
    }
    // A fresh helper (the dock replaces a used one, src/stacks.rs) prepares
    // the folder the dock last opened: type compilation, the selection, the
    // Grid's delegates and their decoded previews, all without mapping the
    // window, which would create the graphics context. Only an idle helper
    // warms; the next opening replaces whatever this prepared.
    function warm(message) {
        if (!hosted || panel.visible || closing || pendingOpen || !message.folder) return;
        const screen = Quickshell.screens.find(s => s.name === message.screen);
        if (!screen) return;
        adopt(message, screen);
        warming = true;
    }
    function focusView() {
        // A hidden Grid/search field can retain focus across resident openings.
        // Fan's Escape handler lives on content, so explicitly return focus there.
        if (grid) gridView.forceActiveFocus();
        else content.forceActiveFocus();
    }
    function hidden() {
        report("closed");
        if (!hosted || hostGone) fileActions.finishPopup();
        else if (pendingOpen) { const next = pendingOpen; pendingOpen = null; receive(next); }
    }
    Connections {
        target: Quickshell
        function onScreensChanged() {
            if (!app.hosted || !app.outputName || Quickshell.screens.some(s => s.name === app.outputName)) return;
            // The removed output cannot submit a final frame. Retire its lease
            // explicitly, keeping the native action/drag owner alive in memory.
            app.closing = true;
            filterDelay.stop();
            captureDelay.stop();
            source.cancel();
            fileActions.dismissPopup();
            motion.stop();
            finalFrame.cancel();
            app.progress = 0;
            app.hideSurface();
            app.hidden();
        }
    }
    property int bottomMargin: Number(Quickshell.env("SURFBOARD_STACK_BOTTOM") || "90")
    // The output's fractional scale from the dock (0: unknown, standalone).
    property real outputScale: 0
    property real requestedX: Number(Quickshell.env("SURFBOARD_STACK_X") || "-1")
    // Where the Grid's pointer aims, in screen x: the folder tile's live
    // centre while the dock magnifies, else (-1) the resting anchor.
    property real arrowAnchor: -1
    property int requestedLimit: Number(Quickshell.env("SURFBOARD_STACK_LIMIT") || (grid ? "50" : "8"))
    readonly property var sorts: ["name", "added", "modified", "created", "kind"]

    // A close requested while a file is being dragged (host close, focus
    // loss) waits for the native source to be released; see dragFinished.
    property bool closeAfterDrag: false
    // Set while this shell hides its own window, so a window that goes away
    // otherwise (surfaceClosed) is told apart.
    property bool hidingSurface: false
    function hideSurface() {
        hidingSurface = true;
        panel.visible = false;
        hidingSurface = false;
    }
    // The window went without a close from here: the compositor closed the
    // layer surface and Quickshell closed the window (a refused close comes
    // back as an animated close, `onClosing` below, so this is the case that
    // could not be refused). No frame is left to animate: settle as a
    // finished close, so the host restores the folder tile and the dock, and
    // the next opening animates from nothing.
    function surfaceClosed() {
        console.log("Stack window closed by the compositor");
        motion.stop();
        finalFrame.cancel();
        progress = 0;
        if (closing) hidden();
        else close();
    }
    function close() {
        if (closing) return;
        if (fileActions.dragging) { closeAfterDrag = true; return; }
        closing = true;
        fileActions.dismissPopup();
        report("closing");
        filterDelay.stop();
        captureDelay.stop();
        source.cancel();
        if (!panel.visible) { motion.stop(); progress = 0; hidden(); return; }
        motion.to = 0;
        motion.restart();
    }
    function activate(uri) {
        if (!uri) return;
        fileActions.open(uri);
    }
    NumberAnimation {
        id: motion
        target: app; property: "progress"
        to: 1; duration: app.grid ? 240 : (app.closing ? 220 : 300); easing.type: Easing.OutCubic
        onFinished: {
            if (app.closing) {
                // Keep mapped until the terminal QML/blur state reaches Qt's
                // buffer commit; hiding here retains the preceding blur frame.
                finalFrame.arm();
            } else { app.report("shown"); captureDelay.start(); }
        }
    }
    FolderSource {
        id: source
        objectName: "stackFolderSource"
        incremental: app.grid
        videoPreviews: ThumbnailStyle.videoPreviews
        videoLimit: ThumbnailStyle.videoLimit
        cacheMib: ThumbnailStyle.cacheMib
        folder: Quickshell.env("SURFBOARD_STACK_FOLDER")
        sort: Quickshell.env("SURFBOARD_STACK_SORT") || "modified"
        limit: app.grid ? Math.min(50, app.requestedLimit)
            : FanLayout.itemLimit(panel.screen.height-app.bottomMargin-24, app.requestedLimit, FanStyle.bend)
        onSelectionReady: {
            // A warm-up only prepares: the window maps with the opening.
            if (app.warming) { app.warming = false; return; }
            if (!app.gridSized) {
                app.gridRows = Math.ceil(model.count / gridView.columnsFor(panel.implicitWidth));
                app.gridSized = true;
            }
            if (!panel.visible) {
                if (!app.grid) fan.layoutProbe();
                panel.visible = true;
                motion.restart();
                app.focusView();
            }
        }
        onErrorChanged: {
            if (app.warming) { if (error) app.warming = false; return; }
            // An unavailable Grid opens one row tall around its explanation.
            if (error && !app.gridSized) { app.gridRows = 1; app.gridSized = true; }
            if (error && !panel.visible) {
                if (!app.grid) fan.layoutProbe();
                panel.visible = true; motion.restart(); app.focusView();
            }
        }
        Component.onCompleted: { if (!app.hosted) refresh(); }
    }
    Timer {
        id: filterDelay; interval: 140
        onTriggered: source.refresh()
    }
    Timer {
        id: captureDelay; interval: 1500
        onTriggered: {
            const destination = Quickshell.env("SURFBOARD_STACK_CAPTURE");
            if (destination && !content.grabToImage(result => {
                console.log("Stack capture:", result.saveToFile(destination));
            })) console.warn("Stack capture could not be scheduled");
        }
    }
    Timer {
        interval: Number(Quickshell.env("SURFBOARD_STACK_TIMEOUT") || "0")
        running: interval > 0
        onTriggered: app.close()
    }
    PanelWindow {
        id: panel
        objectName: "stackWindow"
        visible: false
        color: "transparent"
        anchors { bottom: true; left: true }
        exclusionMode: ExclusionMode.Ignore
        onVisibleChanged: if (!visible && !app.hidingSurface) app.surfaceClosed()
        // KWin maps layer-shell namespaces to window types. An arbitrary app
        // name becomes Normal, allowing effects to decorate the transparent
        // window rectangle independently of our surface alpha. Utility keeps
        // keyboard interaction without normal-window outlines/close effects.
        WlrLayershell.namespace: "utility"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.OnDemand
        // The Fan's message (empty, unavailable) is a dock tooltip: the
        // window is the label, centred on the folder tile.
        readonly property bool fanMessage: !app.grid && fan.showsMessage
        implicitWidth: app.grid ? Math.min(gridView.implicitWidth, screen.width-16)
            : fanMessage ? Math.min(fan.message.implicitWidth, screen.width-16)
            : Math.min(FanLayout.windowWidth(FanStyle.bend), screen.width-16)
        implicitHeight: app.grid ? Math.min(gridView.implicitHeight, screen.height-app.bottomMargin-24)
            : fanMessage ? fan.message.implicitHeight
            : Math.min(FanLayout.heightForSlots(source.selected
                ? Math.max(1, source.model.count + (source.matches > source.model.count ? 1 : 0))
                : source.limit+1, FanStyle.bend), screen.height-app.bottomMargin-24)
        readonly property real pinX: app.requestedX < 0 ? screen.width*0.75 : app.requestedX
        readonly property real originX: app.grid || fanMessage ? width/2 : FanLayout.originX(width, FanStyle.bend)
        margins.bottom: app.bottomMargin
        margins.left: Math.round(Math.max(8, Math.min(screen.width-width-8, pinX-originX)))
        // Fan gaps remain local dismissal targets. Outside input reaches its
        // destination; focus loss and the open folder's dock control dismiss us.
        mask: wholeRegion
        Region { id: wholeRegion; item: content }
        BackgroundEffect.blurRegion: app.progress > 0 ? wholeRegion : null

        Item {
            id: content
            objectName: "stackContent"
            anchors.fill: parent
            enabled: !app.closing
            focus: true
            Keys.onEscapePressed: app.close()
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onPressed: app.close()
            }
            // Blur coverage follows this window's alpha ramp (kind
            // alpha-threshold at the pill fill alpha), so the thumbnails' soft
            // shadows fade their blur with the shadow instead of blurring the
            // backdrop out to a hard contour. Needs the effect's alpha-threshold
            // capability; otherwise the compositor's default alpha path stays.
            // Grid's body is the plate fill, lighter than the pills; below
            // the threshold it would get partial blur (coverage = alpha / T).
            BlurShape {
                id: stackBlurShape
                objectName: "stackBlurShape"
                threshold: app.grid ? PlateStyle.fillColor.a : TooltipStyle.fillColor.a
                enabled: panel.visible
                onStateChanged: console.log("Stack blur shape:", status)
            }
            FileActions {
                id: fileActions
                objectName: "stackFileActions"
                pinnable: app.hosted
                onPinRequested: uris => host.send({event: "pin", uris: uris})
                onActionAccepted: app.close()
                // A drop somewhere closes the stack; a drag abandoned (Escape,
                // released over the stack or anywhere nothing takes it) leaves
                // it open to pick again.
                onDragFinished: accepted => {
                    const requested = app.closeAfterDrag;
                    app.closeAfterDrag = false;
                    if (accepted || requested) app.close();
                }
                onFinished: Qt.quit()
                onFailed: (summary, message) => app.notify(summary, message)
                onLaunched: (name, pids) => app.launched(name, pids)
                onInteractingChanged: {
                    if (dragging) { filterDelay.stop(); source.cancel(); }
                    if (!interacting && app.pendingOpen) Qt.callLater(() => {
                        if (app.pendingOpen) app.receive(app.pendingOpen);
                    });
                    if (!interacting && app.hostGone) app.close();
                }
            }
            // Alt+F4 (KWin's close): the compositor sends the layer surface
            // `closed` and waits for the client, and Quickshell closes the
            // window. Refused here, it closes as Escape does, animated; the
            // surface goes when the close is done.
            Connections {
                target: content.Window.window
                function onClosing(close) {
                    close.accepted = false;
                    console.log("Stack window close requested; closing");
                    app.close();
                }
            }
            FocusDismissal {
                enabled: panel.visible && !app.closing
                active: content.Window.active
                suspended: fileActions.interacting
                onDismissed: {
                    console.log("Stack focus left; dismissing");
                    app.close();
                }
            }
            SurfaceFade {
                id: surfaceFade
                multiplier: app.progress
                Component.onCompleted: console.log("Stack native surface fade:", available)
            }
            FrameCompletion {
                id: finalFrame
                onSubmitted: {
                    if (!app.closing) return;
                    console.log("Stack terminal frame submitted; dismissing");
                    app.hideSurface();
                    app.hidden();
                }
            }
            FanView {
                id: fan
                anchors.fill: parent
                visible: !app.grid
                source: source
                fileManager: app.fileManager
                progress: app.progress
                nativeFade: surfaceFade.available
                probeAppId: stackBlurShape.appId ? stackBlurShape.appId + "@utility" : ""
                probing: !app.grid
                restWidth: panel.implicitWidth
                restHeight: panel.implicitHeight
                messageArrowX: panel.pinX - panel.margins.left
                onActivated: uri => app.activate(uri)
                onMenuRequested: (anchor, uri, position) => fileActions.showMenu(anchor, uri, position)
                onDragRequested: (uri, icon, preview) => fileActions.startDrag(uri, icon, preview)
            }
            StackViews.GridView {
                id: gridView
                objectName: "stackGridView"
                anchors.fill: parent
                visible: app.grid
                focus: app.grid
                source: source
                title: app.title
                rows: app.gridRows
                previewScale: app.outputScale
                subtitleMode: savedState.gridSubtitle
                onSubtitleModeChosen: mode => savedState.gridSubtitle = mode
                arrowX: (app.arrowAnchor < 0 ? panel.pinX
                    : Math.max(0, Math.min(panel.screen.width, app.arrowAnchor))) - panel.margins.left
                progress: app.progress
                contentOpacity: surfaceFade.available ? 1 : app.progress
                // Waiting for a selection; a folder that failed has none coming.
                filterPending: filterDelay.running || (!source.selected && !source.error)
                onActivated: uri => app.activate(uri)
                onMenuRequested: (anchor, uri, position) => fileActions.showMenu(anchor, uri, position)
                onDragRequested: (uri, icon, preview) => fileActions.startDrag(uri, icon, preview)
                onItemsActivated: uris => fileActions.openItems(uris)
                onItemsMenuRequested: (anchor, uris, position) => fileActions.showItemsMenu(anchor, uris, position)
                onItemsDragRequested: (uris, icons, previews) => fileActions.startItemsDrag(uris, icons, previews)
                onDismissed: app.close()
                onFilterChanged: query => {
                    // Reject old results as soon as text changes, including
                    // during the debounce interval before the replacement scan.
                    source.cancel();
                    source.query = query;
                    filterDelay.restart();
                }
            }
        }
    }
}
