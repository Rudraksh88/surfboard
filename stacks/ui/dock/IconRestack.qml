import QtQuick

// The icon window's map order over the plate once either surface is made
// anew (docs/qml-dock-port.md "Output loss", src/icon_stacking.rs). When an
// output goes away (a VT switch, a monitor unplugged or disabled) KWin
// destroys the layer surfaces on it: Quickshell then closes this window
// behind the shell's back, and gtk-layer-shell maps the plate again, above
// the icons (same layer, later map). The window reports its loss
// (`surfacelost`) and maps again when the host says the plate is up
// (`restackIcons`), which it also says after a plate re-map alone.
QtObject {
    id: restack

    required property var dock
    // The icon window: its `visible` binds to dock.iconsStacked && !remapping.
    required property var window
    required property var magnifier
    required property var interaction

    // True for one turn while the window maps again: the binding passes
    // through false, so Quickshell makes the window a new surface, which KWin
    // stacks above every surface mapped before it.
    property bool remapping: false
    // The window lost its surface and waits for the host's restack.
    property bool lost: false

    // The window's `visible` changed. Our own re-map and the startup
    // handshake (not stacked yet) aside, a hidden window lost its surface.
    function visibleChanged() {
        if (window.visible || remapping || lost || !dock.iconsStacked) return;
        lost = true;
        console.warn("[surface] the icon window lost its surface (its output went away?); waiting for the plate");
        // No crossing will ever come from a window that is gone.
        magnifier.hostLeft();
        interaction.left();
        dock.send({ type: "surfacelost" });
    }

    // The host: the plate mapped again (or the icons were lost with the
    // plate up). Map the window again so it lands above the plate.
    function remap() {
        if (!dock.iconsStacked || remapping) return;
        console.log("[surface] mapping the icon window again above the plate" + (lost ? " (it was lost)" : ""));
        lost = false;
        remapping = true;
        Qt.callLater(() => { restack.remapping = false; });
    }
}
