import QtQuick
import Quickshell
import Quickshell.Wayland
import Surfboard.Stacks.Native

// Separate, unblurred input surfaces: never enlarge the animated stack buffer.
// The first outside click is consumed. Native menus/drags temporarily own input.
Scope {
    id: root
    required property var target
    property bool enabled: false
    signal dismissed()
    Variants {
        model: Quickshell.screens
        PanelWindow {
            id: guard
            objectName: "stackOutsideGuard"
            required property var modelData
            screen: modelData
            visible: root.enabled
            color: "transparent"
            anchors { left: true; right: true; top: true; bottom: true }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.namespace: "utility"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            WlrLayershell.layer: WlrLayer.Overlay
            // Transparent pixels alone do not opt out of compositor force-blur.
            // This input-only window stays at zero surface alpha, including its
            // first mapped commit and every recreation after a native menu.
            // Surface alpha does not change its Wayland input region.
            SurfaceFade { multiplier: 0 }
            mask: Region {
                item: input
                Region {
                    intersection: Intersection.Subtract
                    x: root.target.margins.left
                    y: guard.height - root.target.margins.bottom - root.target.height
                    width: guard.screen === root.target.screen ? root.target.width : 0
                    height: guard.screen === root.target.screen ? root.target.height : 0
                }
            }
            MouseArea {
                id: input
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onPressed: root.dismissed()
            }
        }
    }
}
