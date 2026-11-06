// The host-drawn surfaces above an icon, as App.svelte drives them
// (docs/qml-dock-parity.md sections 9 and 22a): the thumbnail popup (dwell,
// corridor grace, picks, spec refresh) and a folder pin's stack (open, close,
// the close arrow, the live anchor).
import QtQuick
import "lib/thumbnail-session.mjs" as Thumbs
import "lib/stack-control.mjs" as StackControl
import "lib/menu-session.mjs" as MenuSession

QtObject {
    id: popups
    required property var dock
    required property var tileSet
    required property var menus

    // --- thumbnail popup ----------------------------------------------------
    // { g, key, token, viaHover, openedAt } | null
    property var thumbs: null
    property bool available: true
    property bool singleWindow: false
    property var previewSettings: ({ thumbnail_width: 280, thumbnail_height: 160, tile_gap: 16, panel_padding: 12 })
    property string hoverKey: ""
    property bool popupHovered: false
    property real lastPressAt: 0
    property var dwellTimer: null
    property var graceTimer: null
    property string lastSpecJson: ""
    property var lastArrowOffsetX: null
    readonly property var nextToken: MenuSession.createMenuTokenSource({ sessionId: "dock-" + Date.now().toString(36) })

    readonly property real dwellMs: Number(dock.behaviorSettings.thumbnail_dwell_ms) || 0
    readonly property real graceMs: Number(dock.behaviorSettings.thumbnail_grace_ms) || 0
    readonly property real clickGraceMs: Math.max(250, dwellMs)

    function eligible(g) {
        return Thumbs.isThumbnailEligible(g, { available: available, singleWindow: singleWindow,
                                               isSeparator: tileSet.isSeparator });
    }

    // The tile nearest the cursor on a hover frame (null: off the dock).
    function noteHover(g) {
        const key = g ? tileSet.keyOf(g) : "";
        if (key === hoverKey) return;
        hoverKey = key;
        dock.clearTimer(dwellTimer);
        dwellTimer = null;
        if (thumbs) {
            // Off the popup's own icon: grace countdown; back on it: keep alive.
            if (key === thumbs.key) cancelGrace();
            else startGrace();
            if (key === thumbs.key) return;
        }
        if (!eligible(g)) return;
        if (menus.menu) return;
        dwellTimer = dock.setTimer(() => {
            dwellTimer = null;
            open(key, true);
        }, dwellMs);
    }

    // Click-open (a multi-window primary action): no dwell.
    function openNow(g) {
        dock.clearTimer(dwellTimer);
        dwellTimer = null;
        hoverKey = tileSet.keyOf(g);
        open(hoverKey, false);
    }

    function open(key, viaHover) {
        if (!dock.startupDone || menus.menu) return;
        if (hoverKey !== key) return;   // the cursor moved on during the dwell
        const index = tileSet.slotOf(key);
        const g = index >= 0 ? tileSet.displayTiles[index] : null;
        if (!eligible(g)) return;
        // One popup at a time: an open stack closes first.
        if (stackPin && stackControl.takeClose(stackPin)) {
            stackPin = null;
            dock.send({ type: "closestack" });
        }
        thumbs = { g: g, key: key, token: nextToken(), viaHover: viaHover, openedAt: Date.now() };
        cancelGrace();
        popupHovered = false;
        dock.refreshTooltip();   // the popup replaces the name tooltip
        const spec = specFor(g, index);
        lastArrowOffsetX = spec.arrowOffsetX;
        lastSpecJson = specKey(spec);
        dock.send({ type: "thumbs", spec: spec });
    }

    function specFor(g, index) {
        const anchors = Thumbs.thumbnailAnchors(dock.restCentre(index), dock.visualOffsets[tileSet.keyOf(g)]);
        return Object.assign({ token: thumbs.token }, anchors, {
            bottom: dock.tooltipAnchorBottom,
            icon: g.icon || "",
            thumbnailWidth: previewSettings.thumbnail_width,
            thumbnailHeight: previewSettings.thumbnail_height,
            tileGap: previewSettings.tile_gap,
            panelPadding: previewSettings.panel_padding,
            windows: Thumbs.buildThumbnailWindows(g)
        });
    }

    // The host's physical conversion depends on these settings too.
    function specKey(spec) {
        const g = dock.geometry;
        return `${g.marginBottom}:${g.zoomBump > 0 ? 1 : 0}:${dock.behaviorSettings.tooltip_offset_px}:${Thumbs.thumbnailSpecKey(spec)}`;
    }

    function syncArrow() {
        if (!thumbs) return;
        const raw = dock.visualOffsets[thumbs.key];
        if (!Number.isFinite(raw)) return;
        const offset = Math.round(raw * 4) / 4;
        if (offset === lastArrowOffsetX) return;
        lastArrowOffsetX = offset;
        dock.send({ type: "thumbanchor", offset_x: offset });
    }

    function startGrace() {
        if (!thumbs || graceTimer || popupHovered) return;
        graceTimer = dock.setTimer(() => {
            graceTimer = null;
            // Only the popup: a dwell armed for another group survives.
            if (!popupHovered && hoverKey !== (thumbs ? thumbs.key : "")) closePopup();
        }, graceMs);
    }
    function cancelGrace() {
        dock.clearTimer(graceTimer);
        graceTimer = null;
    }

    // The popup itself (grace expiry, group gone); pending dwells survive.
    function closePopup() {
        cancelGrace();
        popupHovered = false;
        if (!thumbs) return;
        thumbs = null;
        lastArrowOffsetX = null;
        dock.send({ type: "closethumbs" });
        dock.refreshTooltip();
    }

    // Click, scroll, menu, hide: popup and dwell both die.
    function dismiss() {
        dock.clearTimer(dwellTimer);
        dwellTimer = null;
        closePopup();
    }

    function onEvent(e) {
        if (!e || typeof e !== "object") return;
        if (e.event === "unavailable") {
            available = false;
            thumbs = null;
            lastArrowOffsetX = null;
            return;
        }
        if (e.event === "exit") {
            if (thumbs) {
                thumbs = null;
                lastArrowOffsetX = null;
            }
            return;
        }
        if (!thumbs || e.token !== thumbs.token) return;
        if (e.event === "hover") {
            popupHovered = Boolean(e.inside);
            if (popupHovered) cancelGrace();
            else startGrace();
        } else if (e.event === "pick" && typeof e.id === "string") {
            const action = Thumbs.resolveThumbnailPick(thumbs, e.token, e.id, tileSet.displayTiles, tileSet.keyOf);
            if (action && action.type === "activate") {
                dock.send(action);
                dismiss();
            } else if (action && action.type === "close") {
                dock.send(action);   // the popup stays; the task stream prunes it
            } else if (action && (action.type === "minimize" || action.type === "windowstate")) {
                dock.send(action);   // the popup stays; the task stream repaints the tile
            }
        }
    }

    function refresh() {
        if (!thumbs) return;
        const index = tileSet.slotOf(thumbs.key);
        const g = index >= 0 ? tileSet.displayTiles[index] : null;
        if (!g || g.app_id !== thumbs.g.app_id || (g.windows || []).length === 0) {
            closePopup();
            return;
        }
        const spec = specFor(g, index);
        const json = specKey(spec);
        if (json === lastSpecJson) return;
        lastSpecJson = json;
        lastArrowOffsetX = spec.arrowOffsetX;
        thumbs = Object.assign({}, thumbs, { g: g });
        dock.send({ type: "updatethumbs", spec: spec });
    }

    function setConfig(c) {
        singleWindow = Boolean(c && c.single_window);
        previewSettings = {
            thumbnail_width: Number(c && c.thumbnail_width) || 280,
            thumbnail_height: Number(c && c.thumbnail_height) || 160,
            tile_gap: Number.isFinite(Number(c && c.tile_gap)) ? Number(c.tile_gap) : 16,
            panel_padding: Number(c && c.panel_padding) || 12
        };
        refresh();
    }

    // --- stacks -------------------------------------------------------------
    property bool stackOpen: false
    property var stackPin: null
    // The span the open stack covers in the tooltip band.
    property var stackZone: null
    readonly property var stackControl: StackControl.createStackControl()
    readonly property var stackAnchor: StackControl.createStackAnchor()

    function stackState(state) {
        stackOpen = Boolean(state.open);
        stackPin = stackControl.update(state);
        stackAnchor.follow(stackPin);
        syncStackAnchor();
        stackZone = stackOpen && Array.isArray(state.zone) ? state.zone : null;
        // Only an opening displaces the popup: the closing report of a click
        // that opened a popup must not undo it.
        if (stackPin) dismiss();
        dock.refreshTooltip();
    }

    function syncStackAnchor() {
        const offset = stackAnchor.next({ get: key => dock.visualOffsets[key] });
        if (offset !== null) dock.send({ type: "stackanchor", id: stackAnchor.key, offset_x: offset });
    }

    // A folder pin's primary action. True when it handled the click.
    function toggleStack(g) {
        if (stackControl.takeClose(g.kind === "folder" ? g.id : null)) {
            stackPin = null;   // the arrow reverts now; a further click reopens
            dock.send({ type: "closestack" });
            return true;
        }
        if (g.kind !== "folder") return false;
        const index = tileSet.displayTiles.findIndex(tile => tile.id === g.id);
        if (index < 0) return true;
        dismiss();
        dock.send({ type: "stack", id: g.id, offset_x: dock.restCentre(index), bottom: dock.tooltipAnchorBottom });
        // The body opens at rest; its pointer starts at the live centre.
        stackAnchor.follow(g.id);
        syncStackAnchor();
        return true;
    }

    property var helperWarm: null
    function syncHelper() {
        if (!dock.startupDone) return;
        const warm = dock.pins.some(pin => pin.kind === "folder");
        if (warm === helperWarm) return;
        helperWarm = warm;
        dock.send({ type: "stackhelper", warm: warm });
    }
}
