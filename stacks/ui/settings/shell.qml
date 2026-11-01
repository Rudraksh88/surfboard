// Settings in QML (docs/qml-dock-port.md, slice 7): its own Quickshell
// process, started by the host on open (src/settings_view.rs) and gone when
// the window closes or the host goes away. The host keeps every setting's
// logic; this is the window, its chrome and the controls.
import QtQuick
import Quickshell

ShellRoot {
    Host {
        id: host
        onPresent: window.presentWindow()
        onDisconnected: window.closeWindow()
    }

    SettingsWindow {
        id: window
        host: host
    }

    Component.onCompleted: {
        // a file watcher reload would rebuild the window under the host
        Quickshell.watchFiles = false;
        host.send({ type: "ready" });
    }
}
