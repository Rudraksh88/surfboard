import QtQuick

// The window's keyboard plumbing (KeyFocus): Tab and Shift+Tab as shortcuts,
// which run before the focused item gets the key and so see every Tab; the
// watcher that hands focus lost to the window to `fallback` (the shell, which
// handles Escape and the scroll keys); and, as the window's topmost item, a
// press catcher that hides the focus rings and passes every press on to what
// is under it, menus and the picker included. The catcher is a pointer
// handler, not a MouseArea: a MouseArea carries a cursor of its own (the
// arrow), and as the topmost item it hid every cursor under it, the resize
// edges', the header's and the picker's (2026-12-03, rig cursorprobe).
Item {
    id: keeper

    required property Item fallback

    Shortcut {
        sequences: ["Tab"]
        onActivated: KeyFocus.tab(true, keeper.fallback)
    }
    Shortcut {
        sequences: ["Shift+Tab"]
        onActivated: KeyFocus.tab(false, keeper.fallback)
    }

    readonly property Item focusItem: Window.activeFocusItem
    onFocusItemChanged: KeyFocus.moved(focusItem, Window.contentItem, fallback)

    // A passive grab: the press still goes on to what is under it.
    PointHandler {
        acceptedButtons: Qt.AllButtons
        onActiveChanged: if (active) KeyFocus.pressed()
    }
}
