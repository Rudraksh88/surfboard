pragma Singleton
import QtQuick

// The window's overlay layer. Menus, the colour picker and tooltips open in
// it, above the section column's edge fades, as the page portalled them to
// the shell. One menu or picker is open at a time; scrolling, a resize or a
// press outside closes it.
QtObject {
    property Item layer: null
    property Item tips: null
    // the open menu or picker: an item with close(), cancel() and an anchor
    property var current: null
    readonly property bool open: current !== null

    // Stop the anchor's pane before placement; keyboard reveals finish first.
    signal opening(Item anchor, bool keyboard)

    function opened(overlay) {
        if (current && current !== overlay) current.close();
        current = overlay;
    }
    function closed(overlay) {
        if (current === overlay) current = null;
    }
    function dismiss() {
        if (current) current.close();
    }

    function showTip(target, text, above) {
        if (tips) tips.show(target, text, above);
    }
    function updateTip(target, text) {
        if (tips) tips.update(target, text);
    }
    function hideTip(target) {
        if (tips) tips.hide(target);
    }
}
