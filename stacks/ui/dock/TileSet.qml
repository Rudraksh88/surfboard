// The row the surface draws (App.svelte displayTiles and renderTiles,
// docs/qml-dock-parity.md sections 10–12, 15 and 16): the canonical tiles plus
// the ones still animating out at their old slot, each marked entering or
// exiting, and an external drop's placeholder slot; the launch bounces and the
// pin flash. Delegates are keyed by tile key through `model`, so a task update
// re-reads data without recreating them (and their animations).
import QtQuick
import "lib/task-groups.mjs" as Groups

QtObject {
    id: set
    required property var dock
    required property var motion

    // The page's displayTiles: the row without a drop placeholder.
    property var display: []
    // Where an external drop's placeholder sits in it (-1: none).
    property int gapIndex: -1
    // The row as drawn (the page's renderTiles) and each key's index in it,
    // swapped together so no binding sees one without the other.
    property var row: ({ tiles: [], slots: {} })
    readonly property var displayTiles: row.tiles
    readonly property var slots: row.slots
    property bool ready: false
    readonly property string gapKey: "__dropgap__"
    // During the startup reveal only the tiles it froze are drawn, in its
    // order (App.svelte visualTiles); null otherwise.
    property var revealKeys: null

    // A drop holds its gap until the pins it created arrive (beginDropSettle).
    property bool dropSettling: false
    property var pendingDropPinIds: []
    property var dropSettleTimer: null
    property var pendingDropHoverX: null
    // key → true while launching (App.svelte launchingKeys).
    property var launching: ({})
    property var launchTimers: ({})
    property string pressedKey: ""

    readonly property ListModel model: ListModel {}

    readonly property int launchTimeoutMs: 15000

    function keyOf(g) {
        if (!g) return "";
        if (g.render_key) return g.render_key;
        if ((g.kind && g.kind !== "app") || (g.pinned && g.match_spec)) return g.id || "";
        return g.app_id || g.id || ((g.windows || [])[0] || {}).uuid || "";
    }
    function isRunning(g) { return Boolean(g && (g.windows || []).length > 0); }
    function isSeparator(g) { return Boolean(g && g.kind === "separator"); }
    function isPlaceholder(g) { return Boolean(g && g.placeholder); }
    function pinnedCount() { return display.reduce((a, g) => a + (g.pinned ? 1 : 0), 0); }
    function slotOf(key) { const i = slots[key]; return i === undefined ? -1 : i; }
    function tileFor(key) { const i = slotOf(key); return i < 0 ? null : displayTiles[i]; }
    function bounceName() {
        const variant = dock.behaviorSettings.launch_animation;
        return "launch-bounce-" + (variant === "c" || variant === "m" ? variant : "a");
    }

    // --- launch bounce (App.svelte markLaunching / clearLaunching) ----------
    function markLaunching(g) {
        const key = keyOf(g);
        if (!key) return;
        launching = Object.assign({}, launching, { [key]: true });
        dock.clearTimer(launchTimers[key]);
        const timeout = Number.isFinite(g.launch_timeout_ms) ? g.launch_timeout_ms : launchTimeoutMs;
        // Port fix: a timed-out launch lands through the linger too.
        launchTimers[key] = dock.setTimer(() => {
            delete launchTimers[key];
            clearLaunching(key);
        }, timeout);
        const tile = tileFor(key);
        if (!(tile && tile.exiting)) {
            if (motion.running(key, "bounce")) motion.unlinger(key, "bounce");
            else motion.start(key, "bounce", bounceName());
        }
    }

    // Every end of a launch (a window, the process ending, the timeout, a
    // running sibling) finishes the current hop and lands at rest.
    function clearLaunching(key) {
        if (!key) return;
        dock.clearTimer(launchTimers[key]);
        delete launchTimers[key];
        if (!launching[key]) return;
        const next = Object.assign({}, launching);
        delete next[key];
        launching = next;
        motion.linger(key, "bounce");
    }

    // The host: a launch's process ended (port fix, any exit).
    function launchEnded(appId) {
        for (const key of Object.keys(launching)) {
            const tile = tileFor(key);
            if (key === appId || (tile && tile.app_id === appId)) clearLaunching(key);
        }
    }

    // --- pin flash (App.svelte flashPinned) ---------------------------------
    function flashPinned(appId) {
        if (!appId) return;
        const candidates = displayTiles.filter(g => g.pinned && (g.app_id === appId || g.folder_path === appId));
        const targets = candidates.filter(g => !g.match_spec);
        const keys = (targets.length ? targets : candidates).map(keyOf).filter(Boolean);
        for (const key of keys.length ? keys : [appId]) {
            motion.stop(key, "flash");
            motion.start(key, "flash", "pin-flash");
        }
    }

    // --- the row (App.svelte's displayTiles effect) --------------------------
    function apply(tiles) {
        const animateNew = ready && dock.startupDone;
        const incoming = new Map();
        for (const g of tiles) {
            const key = keyOf(g);
            if (key) incoming.set(key, g);
        }
        // Mid-drag: hold the arrangement being dragged, refresh only the data.
        if (dock.dragHeld()) {
            setDisplay(display.map(old => {
                const fresh = incoming.get(keyOf(old));
                return fresh ? Object.assign({}, fresh, { entering: Boolean(old.entering), exiting: Boolean(old.exiting) }) : old;
            }));
            return;
        }
        const previous = display;
        const prev = new Map(previous.map(g => [keyOf(g), g]));
        const next = [];
        for (const fresh of tiles) {
            const key = keyOf(fresh);
            if (!key) continue;
            const old = prev.get(key);
            if (old && !old.exiting) {
                next.push(Object.assign({}, fresh, { entering: Boolean(old.entering), exiting: false }));
            } else {
                // New, or back before its exit finished: enter from 0%.
                motion.stop(key, "exit");
                next.push(Object.assign({}, fresh, { entering: animateNew, exiting: false }));
                if (animateNew) {
                    motion.stop(key, "enter");
                    motion.start(key, "enter", "icon-enter");
                }
            }
        }
        // Gone from the canonical tiles: animate out near the old slot.
        for (let i = 0; i < previous.length; i++) {
            const old = previous[i];
            const key = keyOf(old);
            if (incoming.has(key)) continue;
            if (!old.exiting) {
                // An exit drops the enter animation and starts from identity.
                motion.stop(key, "enter");
                motion.stop(key, "bounce");
                motion.start(key, "exit", "icon-exit");
            }
            next.splice(Math.min(i, next.length), 0,
                old.exiting ? old : Object.assign({}, old, { entering: false, exiting: true }));
        }
        for (const g of tiles)
            if (isRunning(g)) clearLaunching(keyOf(g));
        for (const key of Object.keys(launching)) {
            const launched = tiles.find(g => keyOf(g) === key);
            if (Groups.launchSatisfiedByRunningSibling(launched, tiles) || !incoming.has(key)) clearLaunching(key);
        }
        // A drop is settling and the exact pins it created just arrived: drop
        // the placeholder in this same update, so the row does not close and
        // reopen.
        if (dropSettling && droppedPinsPresent(next)) {
            display = next;
            finishDropLanding();
        } else {
            setDisplay(next);
        }
        ready = true;
    }

    function setDisplay(next) {
        display = next;
        render();
    }

    // The drawn row: the display (or the startup reveal's tiles) with the drop
    // placeholder spliced in.
    function render() {
        let tiles = display.slice();
        if (revealKeys) {
            const byKey = new Map(tiles.map(g => [keyOf(g), g]));
            tiles = revealKeys.map(key => byKey.get(key)).filter(Boolean);
        }
        if (gapIndex >= 0)
            tiles.splice(Math.max(0, Math.min(tiles.length, gapIndex)), 0,
                         { placeholder: true, kind: "placeholder", render_key: gapKey, windows: [] });
        if (JSON.stringify(tiles) === JSON.stringify(row.tiles)) return;
        const map = {};
        tiles.forEach((g, i) => { map[keyOf(g)] = i; });
        row = { tiles: tiles, slots: map };
        sync(tiles.map(keyOf));
    }

    function setRevealKeys(keys) {
        revealKeys = keys;
        render();
    }
    // Tiles that arrived during the startup reveal enter once it is done.
    function enterLate(keys) {
        if (keys.length === 0) return;
        const late = new Set(keys);
        display = display.map(g => late.has(keyOf(g)) ? Object.assign({}, g, { entering: true, exiting: false }) : g);
        for (const key of keys) {
            motion.stop(key, "enter");
            motion.start(key, "enter", "icon-enter");
        }
    }

    // Drag release: move the dragged tile to `target`, clamped to the pinned
    // tiles (App.svelte reorderDisplayTile). The landed index, or -1.
    function reorder(key, target) {
        const from = display.findIndex(g => keyOf(g) === key);
        if (from < 0) return -1;
        const to = Math.max(0, Math.min(pinnedCount() - 1, target));
        if (to === from) return to;
        const next = display.slice();
        const moved = next.splice(from, 1)[0];
        next.splice(Math.min(to, next.length), 0, moved);
        setDisplay(next);
        return to;
    }

    // --- external drop gap (App.svelte openDropGap / closeDropGap / settle) --
    function openGap(index) {
        if (gapIndex === index) return;
        gapIndex = index;
        render();
    }
    function closeGap() {
        dock.clearTimer(dropSettleTimer);
        dropSettleTimer = null;
        dropSettling = false;
        pendingDropPinIds = [];
        pendingDropHoverX = null;
        gapIndex = -1;
        render();
    }
    // Hold the gap after a drop until its pins arrive; 400 ms closes it if
    // nothing pins.
    function beginDropSettle(hoverX) {
        dropSettling = true;
        pendingDropPinIds = [];
        pendingDropHoverX = hoverX;
        dock.clearTimer(dropSettleTimer);
        dropSettleTimer = dock.setTimer(() => {
            dropSettleTimer = null;
            dropSettling = false;
            closeGap();
        }, 400);
    }
    function droppedPinsPresent(list) {
        return pendingDropPinIds.length > 0 && pendingDropPinIds.every(id => list.some(g => g.id === id));
    }
    // dropResult: flash what was already pinned; nothing new closes the gap now.
    function dropResult(added, already) {
        if (Array.isArray(already)) already.forEach(id => flashPinned(id));
        pendingDropPinIds = Array.isArray(added) ? added : [];
        if (pendingDropPinIds.length === 0) closeGap();
        else if (droppedPinsPresent(display)) finishDropLanding();
    }
    function finishDropLanding() {
        const hoverX = pendingDropHoverX;
        dropSettling = false;
        dock.clearTimer(dropSettleTimer);
        dropSettleTimer = null;
        pendingDropPinIds = [];
        pendingDropHoverX = null;
        gapIndex = -1;
        render();
        if (hoverX !== null) dock.dropLanded(hoverX);
    }

    // Bring the keyed model to `keys` with moves, inserts and removals, so
    // surviving delegates are kept.
    function sync(keys) {
        const wanted = new Set(keys);
        for (let i = model.count - 1; i >= 0; i--)
            if (!wanted.has(model.get(i).tileKey)) model.remove(i);
        for (let i = 0; i < keys.length; i++) {
            if (i < model.count && model.get(i).tileKey === keys[i]) continue;
            let found = -1;
            for (let j = i + 1; j < model.count; j++)
                if (model.get(j).tileKey === keys[i]) { found = j; break; }
            if (found >= 0) model.move(found, i, 1);
            else model.insert(i, { tileKey: keys[i] });
        }
    }

    function onFinished(key, slot) {
        if (slot === "enter") {
            const i = display.findIndex(g => keyOf(g) === key);
            if (i >= 0 && display[i].entering) {
                const next = display.slice();
                next[i] = Object.assign({}, next[i], { entering: false });
                setDisplay(next);
            }
        } else if (slot === "exit") {
            clearLaunching(key);
            setDisplay(display.filter(g => keyOf(g) !== key));
        }
    }

    readonly property Connections finishes: Connections {
        target: set.motion
        function onFinished(key, slot) { set.onFinished(key, slot); }
    }
}
