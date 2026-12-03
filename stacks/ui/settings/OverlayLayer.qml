import QtQuick
import "lib/window-frame.mjs" as Frame

// Menus and the picker open above this dismissal catcher. Outside presses
// still reach the content, except on the active anchor (which would reopen
// its overlay on release) or where they would move or resize the window.
// The catcher exists only while an overlay is open: a MouseArea carries a
// cursor (the arrow), and even disabled it hid every cursor under it, the
// resize edges' among them (2026-12-03, rig settingsresize bisect).
Item {
    id: layer

    Component.onCompleted: Overlays.layer = layer
    Component.onDestruction: if (Overlays.layer === layer) Overlays.layer = null

    MouseArea {
        anchors.fill: parent
        visible: Overlays.open
        acceptedButtons: Qt.AllButtons
        onPressed: mouse => {
            const anchor = Overlays.current.anchor;
            const anchorHit = anchor && anchor.contains(anchor.mapFromItem(layer, mouse.x, mouse.y));
            Overlays.dismiss();
            const frameHit = Frame.dragHandle(mouse.x, mouse.y, width)
                || Frame.resizeEdges(mouse.x, mouse.y, width, height) !== 0;
            mouse.accepted = anchorHit || frameHit;
        }
    }
}
