import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Surfboard.Stacks.Native
import "surfaces"
import "." as StackViews

Scope {
    id: app
    readonly property bool grid: Quickshell.env("SURFBOARD_STACK_VIEW") === "grid"
    property real progress: 0
    property bool closing: false
    readonly property int bottomMargin: Number(Quickshell.env("SURFBOARD_STACK_BOTTOM") || "90")
    readonly property real requestedX: Number(Quickshell.env("SURFBOARD_STACK_X") || "-1")
    readonly property int requestedLimit: Number(Quickshell.env("SURFBOARD_STACK_LIMIT") || (grid ? "50" : "8"))

    function close() {
        if (closing) return;
        closing = true;
        filterDelay.stop();
        captureDelay.stop();
        source.cancel();
        if (!panel.visible) { Qt.quit(); return; }
        motion.to = 0;
        motion.restart();
    }
    function activate(uri) {
        if (!uri) return;
        Quickshell.execDetached(["xdg-open", uri]);
        close();
    }
    NumberAnimation {
        id: motion
        target: app; property: "progress"
        to: 1; duration: 240; easing.type: Easing.OutCubic
        onFinished: {
            if (app.closing) {
                // Keep mapped until the terminal QML/blur state reaches Qt's
                // buffer commit; hiding here retains the preceding blur frame.
                finalFrame.arm();
            } else captureDelay.start();
        }
    }
    FolderSource {
        id: source
        folder: Quickshell.env("SURFBOARD_STACK_FOLDER")
        limit: app.grid ? Math.min(50, app.requestedLimit) : Math.min(app.requestedLimit,
            Math.max(1, Math.floor((panel.screen.height-app.bottomMargin-80)/78)-1))
        onSelectionReady: {
            if (!panel.visible) { panel.visible = true; motion.restart(); }
        }
        onErrorChanged: {
            if (error && !panel.visible) { panel.visible = true; motion.restart(); }
        }
        Component.onCompleted: refresh()
    }
    Timer {
        id: filterDelay; interval: 140
        onTriggered: source.refresh()
    }
    Timer {
        id: captureDelay; interval: 1500
        onTriggered: {
            const destination = Quickshell.env("SURFBOARD_STACK_CAPTURE");
            if (destination) content.grabToImage(result => {
                console.log("Stack capture:", result.saveToFile(destination));
            });
        }
    }
    Timer {
        interval: Number(Quickshell.env("SURFBOARD_STACK_TIMEOUT") || "0")
        running: interval > 0
        onTriggered: app.close()
    }
    PanelWindow {
        id: panel
        visible: false
        color: "transparent"
        anchors { bottom: true; left: true }
        exclusionMode: ExclusionMode.Ignore
        // KWin maps layer-shell namespaces to window types. An arbitrary app
        // name becomes Normal, allowing effects to decorate the transparent
        // window rectangle independently of our surface alpha. Utility keeps
        // keyboard interaction without normal-window outlines/close effects.
        WlrLayershell.namespace: "utility"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.OnDemand
        implicitWidth: app.grid ? Math.min(524, screen.width-16) : Math.min(420, screen.width-16)
        implicitHeight: app.grid ? Math.min(650, screen.height-app.bottomMargin-24)
            : Math.min((source.limit+1)*78+24, screen.height-app.bottomMargin-24)
        readonly property real pinX: app.requestedX < 0 ? screen.width*0.75 : app.requestedX
        readonly property real originX: app.grid ? width/2 : width-110
        margins.bottom: app.bottomMargin
        margins.left: Math.round(Math.max(8, Math.min(screen.width-width-8, pinX-originX)))
        mask: app.grid || source.error || !source.model.count ? wholeRegion : fan.inputRegion
        Region { id: wholeRegion; item: content }
        BackgroundEffect.blurRegion: app.progress > 0 ? wholeRegion : null

        Item {
            id: content
            anchors.fill: parent
            enabled: !app.closing
            focus: true
            Keys.onEscapePressed: app.close()
            FocusDismissal {
                enabled: panel.visible && !app.closing
                active: content.Window.active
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
                    panel.visible = false;
                    Qt.quit();
                }
            }
            FanView {
                id: fan
                anchors.fill: parent
                visible: !app.grid
                source: source
                progress: app.progress
                nativeFade: surfaceFade.available
                onActivated: uri => app.activate(uri)
            }
            StackViews.GridView {
                id: gridView
                anchors.fill: parent
                visible: app.grid
                focus: app.grid
                source: source
                columns: Math.max(1,Math.floor((width-24)/100))
                arrowX: panel.pinX-panel.margins.left
                progress: app.progress
                contentOpacity: surfaceFade.available ? 1 : app.progress
                filterPending: filterDelay.running || !source.selected
                onActivated: uri => app.activate(uri)
                onDismissed: app.close()
                onFilterChanged: query => {
                    // Reject old results as soon as text changes, including
                    // during the debounce interval before the replacement scan.
                    source.cancel();
                    source.query = query;
                    filterDelay.restart();
                }
            }
            FileLabel {
                anchors.centerIn: parent
                visible: !!source.error || (source.selected && source.model.count === 0)
                text: source.error || (source.query ? "No matching files" : "This folder is empty")
                maximumWidth: parent.width-20
                opacity: surfaceFade.available ? 1 : app.progress
            }
        }
    }
}
