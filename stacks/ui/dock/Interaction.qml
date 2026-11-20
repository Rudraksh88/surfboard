// Pointer input on the dock surface, as App.svelte handles it
// (docs/qml-dock-parity.md section 21b): left click (launch, activate or
// minimize, the thumbnail popup, a folder's stack), Shift+click and middle
// click (a new window, as the menu's New Window verb), right click
// (icon and dock menus), the wheel cycling a group's windows, press darkening,
// and the edge strip below the icons (ZPR-10) routing all of these to the icon
// column above. Hover and magnification stay with Magnifier.
import QtQuick
import "lib/menu-spec.mjs" as MenuSpec

QtObject {
    id: input
    required property var dock
    required property var tileSet
    required property var menus
    required property var popups
    required property var magnifier
    required property var drag
    // Item hitAt(x, y) → the tile index under a surface point, or -1.
    required property var tiles

    // What the press landed on: { key, strip } (a click acts only on it).
    property var pressTarget: null

    readonly property real wheelStep: 40
    readonly property real wheelCooldownMs: 150
    property real wheelAccum: 0
    property string wheelKey: ""
    property real lastWheelAt: 0

    // --- primary action (App.svelte primary) --------------------------------
    function primary(g) {
        if (popups.toggleStack(g)) return;
        if (!tileSet.isRunning(g)) {
            if (g.app_id) {
                tileSet.markLaunching(g);
                dock.send({ type: "launch", app_id: g.app_id });
            }
            return;
        }
        const windows = g.windows;
        if (windows.length >= 2) {
            const thumbs = popups.thumbs;
            if (thumbs && thumbs.key === tileSet.keyOf(g)) {
                // Unless the dwell only just opened it: the press that asked to
                // see it must not close it.
                const sawItFirst = popups.lastPressAt - thumbs.openedAt >= popups.clickGraceMs;
                if (!thumbs.viaHover || sawItFirst) popups.dismiss();
            } else {
                popups.openNow(g);
            }
            return;
        }
        const w = windows[0];
        dock.send({ type: w.active ? "minimize" : "activate", uuid: w.uuid });
        popups.dismiss();
    }

    // Shift+click and middle click: the menu's New Window verb, or the folder
    // in the file manager. false for tiles without one (Settings,
    // window-scoped), which Shift+click gives the plain click.
    function newWindow(g) {
        if (g.kind === "folder") {
            dock.send({ type: "openfolder", id: g.id });
            return true;
        }
        const command = MenuSpec.newWindowCommand(g);
        if (!command) return false;
        if (!tileSet.isRunning(g)) tileSet.markLaunching(g);
        dock.send(command);
        popups.dismiss();
        return true;
    }

    // Scroll over a grouped icon: one step per WHEEL_STEP of delta.
    function cycleWindows(g, deltaY) {
        const windows = g.windows || [];
        if (windows.length < 2) return;
        const key = tileSet.keyOf(g);
        if (popups.thumbs && popups.thumbs.key !== key) popups.dismiss();
        if (key !== wheelKey) {
            wheelKey = key;
            wheelAccum = 0;
        }
        wheelAccum = Math.max(-wheelStep * 1.5, Math.min(wheelStep * 1.5, wheelAccum + deltaY));
        if (Math.abs(wheelAccum) < wheelStep) return;
        const now = Date.now();
        if (now - lastWheelAt < wheelCooldownMs) return;
        lastWheelAt = now;
        const direction = wheelAccum > 0 ? 1 : -1;
        wheelAccum = 0;
        const active = windows.findIndex(w => w.active);
        const from = active === -1 ? 0 : active;
        dock.send({ type: "activate", uuid: windows[(from + direction + windows.length) % windows.length].uuid });
    }

    // --- hit testing --------------------------------------------------------
    // The icon column a surface x falls in, at the current magnified widths;
    // onColumn is false in the gaps (App.svelte iconColumnAt).
    function columnAt(x) {
        const list = tileSet.displayTiles;
        const n = list.length;
        if (!n) return null;
        const g = dock.layoutGeometry;
        const centre = dock.panelWidth / 2;
        const scales = magnifier.scales;
        const widths = list.map((tile, i) => tileSet.isSeparator(tile) ? g.separatorWidth : g.base * (scales[i] || 1));
        const total = widths.reduce((a, v) => a + v, 0) + Math.max(0, n - 1) * g.tileGap;
        let px = -total / 2;
        let best = -1;
        let bestDistance = Infinity;
        let bestHalf = 0;
        for (let i = 0; i < n; i++) {
            const distance = Math.abs(x - (centre + px + widths[i] / 2));
            if (distance < bestDistance) {
                best = i;
                bestDistance = distance;
                bestHalf = widths[i] / 2;
            }
            px += widths[i] + g.tileGap;
        }
        return best < 0 ? null : { g: list[best], onColumn: bestDistance <= bestHalf };
    }

    // The tile under the pointer: an icon itself, or (ZPR-10) the strip below
    // the icons routed to the column above. { g, strip } or null.
    function targetAt(x, y) {
        if (!dock.startupDone || dock.hidden) return null;
        const index = tiles.hitAt(x, y);
        if (index >= 0) {
            const g = tileSet.displayTiles[index];
            return g && !g.exiting ? { g: g, strip: false } : null;
        }
        if (y < dock.panelHeight - (dock.geometry.padBottom + dock.bottomFill)) return { g: null, strip: true };
        const hit = columnAt(x);
        return hit && hit.onColumn ? { g: hit.g, strip: true } : { g: null, strip: true };
    }

    // --- events -------------------------------------------------------------
    function pressed(x, y, button) {
        if (!dock.startupDone || dock.hidden) return;
        const target = targetAt(x, y);
        const g = target ? target.g : null;
        const left = button === Qt.LeftButton;
        // A press on a showing close arrow is captured: its release closes.
        const capture = popups.stackControl.press(left && g && g.kind === "folder" ? g.id : null);
        // A press on an icon may become a drag (pinned tiles, left button).
        if (g && !target.strip && !capture) drag.press(left ? g : null, x, y);
        pressTarget = g ? { key: tileSet.keyOf(g), strip: target.strip } : null;
        popups.lastPressAt = Date.now();
        menus.dismissNative();
        // Any press dismisses the popup, except one on the popup's own column.
        if (popups.thumbs) {
            const hit = columnAt(x);
            if (!(hit && hit.onColumn && tileSet.keyOf(hit.g) === popups.thumbs.key)) popups.dismiss();
        } else {
            popups.dismiss();
        }
        // Darken a running icon; a launch press gets the bounce instead.
        if (!capture && left && g && !tileSet.isSeparator(g) && tileSet.isRunning(g))
            tileSet.pressedKey = tileSet.keyOf(g);
        // Linux menus open on the press.
        if (button === Qt.RightButton) contextMenu(x, target);
    }

    function released(x, y) {
        tileSet.pressedKey = "";
        drag.release(x, y);
    }

    function clicked(x, y, button, modifiers) {
        const press = pressTarget;
        pressTarget = null;
        // The click that trails a drag is not one.
        if (button === Qt.LeftButton && drag.justDragged) {
            drag.justDragged = false;
            return;
        }
        if (!press) return;
        const target = targetAt(x, y);
        const g = target ? target.g : null;
        if (!g || tileSet.keyOf(g) !== press.key) return;
        if (button === Qt.LeftButton) {
            if (tileSet.isSeparator(g)) return;
            menus.dismissNative();
            if (g.exiting) return;
            const shifted = modifiers & Qt.ShiftModifier;
            if (!shifted || !newWindow(g)) primary(g);
        } else if (button === Qt.MiddleButton && !press.strip && !tileSet.isSeparator(g)) {
            newWindow(g);
        }
    }

    function contextMenu(x, target) {
        const g = target ? target.g : null;
        if (g && !tileSet.isSeparator(g)) {
            menus.openMenu(g);
            return;
        }
        menus.openDockMenu(x, g && tileSet.isSeparator(g) ? g : null);
    }

    // `deltaY` in the page's units: a wheel notch is 40.
    function wheel(x, y, deltaY) {
        const target = targetAt(x, y);
        const g = target ? target.g : null;
        if (g && !tileSet.isSeparator(g)) cycleWindows(g, deltaY);
    }

    // The pointer left the surface or the press was cancelled.
    function left() {
        popups.stackControl.cancelPress();
        tileSet.pressedKey = "";
        pressTarget = null;
        if (menus.menu && menus.menu.pending) menus.dismissNative();
        if (drag.active && !drag.committing) drag.abandon();
    }

    function escapePressed() {
        if (popups.stackOpen) {
            dock.send({ type: "closestack" });
            return true;
        }
        if (menus.menu && menus.menu.pending) {
            menus.dismissNative();
            return true;
        }
        if (drag.active && !drag.committing) {
            drag.abandon();
            return true;
        }
        return false;
    }
}
