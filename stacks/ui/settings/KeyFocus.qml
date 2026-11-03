pragma Singleton
import QtQuick

// Keyboard focus in the Settings window (docs/qml-dock-port.md, slice 7
// keyboard pass). `visible` is the page's :focus-visible: a key moved or used
// the focus since the last pointer press, so focus rings show. The window's
// Tab and Shift+Tab shortcuts walk Qt's focus chain (items with
// `activeFocusOnTab`) through tab(), which keeps to an open picker, does
// nothing while a menu is open, goes on after a control that lost focus by
// being disabled, and announces what it focused so the column can reveal it.
QtObject {
    property bool visible: false
    // the stop that lost focus to the window by being disabled; Tab goes on
    // from it until another item takes focus or the pointer is pressed
    property Item anchor: null
    // the window's active focus item as moved() last saw it
    property Item current: null
    signal arrived(Item item)

    function pressed() {
        visible = false;
        anchor = null;
    }
    function key() {
        visible = true;
    }

    // a key as the name keyboard.mjs takes, or "" for one it never handles
    function action(event) {
        if (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return "";
        const shift = (event.modifiers & Qt.ShiftModifier) !== 0;
        switch (event.key) {
        case Qt.Key_Up: return "up";
        case Qt.Key_Down: return "down";
        case Qt.Key_Left: return "left";
        case Qt.Key_Right: return "right";
        case Qt.Key_PageUp: return "pageup";
        case Qt.Key_PageDown: return "pagedown";
        case Qt.Key_Home: return "home";
        case Qt.Key_End: return "end";
        case Qt.Key_Space: return shift ? "shiftspace" : "space";
        default: return "";
        }
    }

    // Space, Return or Enter on a button: takes the key, and is true when the
    // button should act (not on auto-repeat, nor for a hidden or disabled
    // item, which Qt can leave focused)
    function activation(event, item) {
        if (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return false;
        if (event.key !== Qt.Key_Space && event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter) return false;
        event.accepted = true;
        visible = true;
        return !event.isAutoRepeat && item.visible && item.enabled;
    }

    function within(item, ancestor) {
        for (let at = item; at; at = at.parent)
            if (at === ancestor) return true;
        return false;
    }

    // The window's active focus item changed. A focused item that is disabled
    // or destroyed hands focus to its focus scope (its Loader, else the
    // window's content item); a hidden one keeps it. Focus that falls to an
    // enclosing item that is no stop goes to the shell, which handles Escape
    // and the scroll keys, and Tab goes on from the item that lost it while
    // that still exists.
    function moved(item, root, shell) {
        const from = current;
        current = item;
        const lost = item === root
            || (item && from && item !== shell && !item.activeFocusOnTab && within(from, item));
        if (lost) {
            if (from && from !== shell) anchor = from;
            Qt.callLater(() => {
                if (shell.Window.activeFocusItem === item) shell.forceActiveFocus();
            });
            return;
        }
        if (item && item !== shell) anchor = null;
    }

    function tab(forward, shell) {
        visible = true;
        const overlay = Overlays.current;
        // a menu takes no Tab; a picker keeps it among its own controls
        if (overlay && !overlay.keyScope) return;
        let from = shell.Window.activeFocusItem;
        if (!from) return;
        if (from === shell && anchor) from = anchor;
        // from a focused item that is no stop (the shell, a Loader), its own
        // children come next only for the shell
        const skipInside = from !== shell && !from.activeFocusOnTab;
        let next = from;
        let first = null;
        for (;;) {
            next = next.nextItemInFocusChain(forward);
            if (!next || next === from || next === first) return;
            if (!first) first = next;
            if (skipInside && within(next, from)) continue;
            if (overlay && !within(next, overlay)) continue;
            break;
        }
        next.forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason);
        // a text field reached by Tab selects its text, as the page's did
        if (typeof next.selectAll === "function") next.selectAll();
        arrived(next);
    }
}
