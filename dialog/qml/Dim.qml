import QtQuick
import org.kde.layershell as LayerShell

Window {
    id: root

    readonly property real level: 0.6
    readonly property int fadeIn: 220
    readonly property int fadeOut: 180
    property bool leaving: false
    property bool quitting: false

    visible: false
    color: "transparent"

    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.anchors: (LayerShell.Window.AnchorTop
                                | LayerShell.Window.AnchorBottom
                                | LayerShell.Window.AnchorLeft
                                | LayerShell.Window.AnchorRight)
    LayerShell.Window.keyboardInteractivity:
        LayerShell.Window.KeyboardInteractivityNone
    LayerShell.Window.exclusionZone: -1
    // WindowType::Dock, like the card it backs — see menu/main.cpp.
    LayerShell.Window.scope: "dock"

    function showBackdrop() {
        hideTimer.stop()
        quitting = false
        leaving = false
        visible = true
        Qt.callLater(function() { backdrop.opacity = root.level })
    }

    function hideBackdrop() {
        if (!visible)
            return
        leaving = true
        backdrop.opacity = 0
        hideTimer.restart()
    }

    function beginExit() {
        quitting = true
        if (!visible) {
            Qt.quit()
            return
        }
        hideBackdrop()
    }

    Timer {
        id: hideTimer
        interval: root.fadeOut + 20
        onTriggered: {
            root.visible = false
            root.leaving = false
            if (root.quitting)
                Qt.quit()
        }
    }

    Rectangle {
        id: backdrop
        anchors.fill: parent
        color: "#000000"
        opacity: 0
        Behavior on opacity {
            NumberAnimation {
                duration: root.leaving ? root.fadeOut : root.fadeIn
                easing.type: Easing.OutCubic
            }
        }
        TapHandler { onTapped: dimBridge.reportTap() }
    }
}
