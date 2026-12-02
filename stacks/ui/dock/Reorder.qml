// Reordering pinned tiles by dragging them (docs/qml-dock-parity.md section
// 15), as App.svelte does: a press on a pinned tile becomes a drag after 6 px;
// a follower carries the icon, neighbours shift aside, leaving the dock's zone
// abandons it with a spring home, and a release lands it in its slot with the
// commit spring. The springs are the page's keyframes (the damped response
// sampled at fixed steps, played linearly between them).
import QtQuick
import "lib/spring-settle.mjs" as Settle

Item {
    id: drag
    required property var dock
    required property var tileSet
    required property var magnifier
    required property var popups
    required property var motion

    readonly property real threshold: 6
    readonly property real edgeSlack: 4
    readonly property real safeSide: 120
    readonly property real followerScale: 1.25
    readonly property real restScale: 1
    readonly property real deadzone: 6

    // { key, g, startX, startY } between a press and the drag it may become.
    property var pending: null
    // The dragged tile, from the lift until the follower has handed back.
    property string dragKey: ""
    property int homeIndex: -1
    property int targetIndex: -1
    property bool falling: false
    property bool committing: false
    // Two frames after a release: the shifted neighbours take their new slots
    // without the shift easing back (the page's .row.handoff).
    property bool handoff: false
    // The click that trails a drag is not a click.
    property bool justDragged: false
    readonly property bool active: dragKey !== ""

    // Follower: what it shows ({ separator } or { icon, initial }), its centre
    // in surface px, and its transform.
    property var icon: null
    property real followerX: 0
    property real followerY: 0
    property real followerScaleNow: 1
    property real stretchX: 1
    property real stretchY: 1
    property real skew: 0
    // The lift shadow's strength (1 lifted, 0 landed).
    property real liftShadow: 1
    // How much the landing spring still moves (lib/spring-settle.mjs), set on
    // its frames: a dragged separator stays lit until it settles.
    property real settling: 0

    function base() { return dock.geometry.base; }
    function homeY() { return dock.panelHeight - dock.geometry.padBottom - dock.bottomFill - base() / 2; }

    // The neighbour shift for the tile in `slot` (App.svelte dragShiftFor): the
    // dragged tile's own footprint, so icons slide right past a separator.
    function shiftFor(slot, key) {
        if (!active || committing || key === dragKey) return 0;
        const from = homeIndex, to = targetIndex;
        if (from < 0 || to < 0 || from === to) return 0;
        const shift = dock.widths[from] + dock.geometry.tileGap;
        if (to > from && slot > from && slot <= to) return -shift;
        if (to < from && slot >= to && slot < from) return shift;
        return 0;
    }

    // --- press, move, release (window-level in the page) --------------------
    function press(g, x, y) {
        justDragged = false;
        if (committing) endCommit();
        if (falling) endFall();
        pending = g && g.pinned ? { key: tileSet.keyOf(g), g: g, startX: x, startY: y } : null;
    }

    // Abandon before the cursor leaves the dock: the pill band plus slack and
    // 120 px each side, or lifted above the lifted footprint.
    function outsideZone(x, y) {
        const m = (base() * followerScale) / 2 + edgeSlack;
        const half = dock.plateWidth / 2 + m + safeSide;
        const centre = dock.panelWidth / 2;
        return y < m || x < centre - half || x > centre + half;
    }

    function move(x, y) {
        const p = pending;
        if (!p) return;
        if (!active) {
            if (Math.hypot(x - p.startX, y - p.startY) < threshold) return;
            start(p, x, y);
        }
        if (outsideZone(x, y)) {
            abandon();
            return;
        }
        place(x, y, followerScaleNow);
        retarget(x);
    }

    function start(p, x, y) {
        popups.dismiss();
        tileSet.pressedKey = "";
        dragKey = p.key;
        homeIndex = tileSet.slotOf(p.key);
        targetIndex = homeIndex;
        icon = tileSet.isSeparator(p.g) ? { separator: true }
            : { icon: p.g.icon || "", initial: ((p.g.name || "?").trim()[0] || "?").toUpperCase() };
        falling = false;
        followerScaleNow = followerScale;
        stretchX = 1;
        stretchY = 1;
        skew = 0;
        lift.stop();
        liftShadow = 1;
        place(x, y, followerScale);
        // A bouncing tile stops while it is dragged; it resumes if still launching.
        motion.stop(dragKey, "bounce");
        dock.send({ type: "reorderdrag", on: true });
        // Still the row: no zoom or tooltip, the plate at rest, and the whole
        // window as input so the drag survives leaving the pill.
        magnifier.freeze();
        dock.publish();
    }

    // The follower inside the surface, half its size from each edge.
    function place(x, y, scale) {
        const halfW = ((icon && icon.separator ? dock.geometry.separatorWidth : base()) * scale) / 2;
        const halfH = (base() * scale) / 2;
        followerX = Math.max(halfW, Math.min(dock.panelWidth - halfW, x));
        followerY = Math.max(halfH, Math.min(dock.panelHeight - halfH, y));
    }

    // The nearest resting slot within the pinned tiles; switch only when it is
    // clearly (6 px) closer than the current one.
    function retarget(x) {
        const n = tileSet.displayTiles.length;
        if (n === 0 || homeIndex < 0) return;
        const rowX = x - dock.panelWidth / 2;
        const maxIndex = Math.min(tileSet.pinnedCount() - 1, n - 1);
        const current = targetIndex >= 0 ? targetIndex : homeIndex;
        let nearest = current;
        let distance = Math.abs(rowX - dock.restCentre(current));
        for (let i = 0; i <= maxIndex; i++) {
            const d = Math.abs(rowX - dock.restCentre(i));
            if (d < distance) {
                distance = d;
                nearest = i;
            }
        }
        if (nearest !== current && Math.abs(rowX - dock.restCentre(current)) - distance > deadzone)
            targetIndex = nearest;
    }

    // True when the release ended a drag (the click is swallowed).
    function release(x, y) {
        tileSet.pressedKey = "";
        if (falling || committing) return false;
        const wasDragging = active;
        const key = dragKey;
        const requested = wasDragging && targetIndex >= 0 ? targetIndex : -1;
        const home = homeIndex;
        pending = null;
        if (!wasDragging) return false;
        justDragged = true;
        beginHandoff();
        const landed = requested >= 0 ? tileSet.reorder(key, requested) : -1;
        targetIndex = -1;
        persistOrder();
        const slot = landed >= 0 ? { x: dock.panelWidth / 2 + dock.restCentre(landed), y: homeY() } : { x: x, y: y };
        const moved = landed !== home;
        const direction = moved ? (landed > home ? 1 : -1) : Math.sign(x - slot.x) || 1;
        commit(moved, followerX, followerY, slot.x, slot.y, followerScaleNow, direction);
        // The row settles at rest; the zoom resumes on the next real move.
        magnifier.seedAfterDrag(x);
        dock.publish();
        return true;
    }

    // The new pinned order, by pin id, adopted locally before the host echoes it.
    function persistOrder() {
        const order = tileSet.display.filter(g => g.pinned && g.id).map(g => g.id);
        const byId = new Map(dock.pins.map(p => [p.id, p]));
        const reordered = order.map(id => byId.get(id)).filter(Boolean);
        for (const p of dock.pins) if (!order.includes(p.id)) reordered.push(p);
        dock.pins = reordered;
        dock.send({ type: "reorder", order: order });
    }

    // Leave the drag: back to the pre-drag order, the follower falls home.
    function abandon() {
        if (falling) return;
        pending = null;
        if (!active) return;
        targetIndex = homeIndex;   // shifted neighbours slide back
        const index = homeIndex >= 0 ? homeIndex : Math.max(0, tileSet.slotOf(dragKey));
        fall(dock.panelWidth / 2 + dock.restCentre(index), homeY());
    }

    // --- springs ------------------------------------------------------------
    function dampedSpring(t, zeta, omega) {
        const wd = omega * Math.sqrt(1 - zeta * zeta);
        const env = Math.exp(-zeta * omega * t);
        return env * (Math.cos(wd * t) + ((zeta * omega) / wd) * Math.sin(wd * t));
    }
    // The response at `elapsed` ms: the page samples it at `steps` evenly
    // spaced keyframes and the animation plays linearly between them.
    function sampledResponse(elapsed, spring) {
        const p = Math.min(1, Math.max(0, elapsed / spring.duration));
        const at = p * spring.steps;
        const i = Math.min(spring.steps - 1, Math.floor(at));
        const value = k => dampedSpring((k / spring.steps) * (spring.duration / 1000), spring.zeta, spring.omega);
        return value(i) + (value(i + 1) - value(i)) * (at - i);
    }

    // { duration, steps, zeta, omega, from, to, scale, stretch, skew, done }
    property var spring: null

    function commit(moved, startX, startY, endX, endY, startScale, direction) {
        const pull = Math.min(1, Math.hypot(startX - endX, startY - endY) / 110);
        const intensity = moved ? Math.max(0.45, pull) : Math.max(0.22, pull);
        committing = true;
        run({
            duration: moved ? 680 : 540, steps: moved ? 82 : 66,
            zeta: moved ? 0.38 : 0.46, omega: moved ? 18.5 : 19,
            startX: startX, startY: startY, endX: endX, endY: endY, startScale: startScale,
            stretch: (moved ? 0.14 : 0.055) * intensity,
            skew: (moved ? 5.5 : 1.5) * direction * intensity,
            done: endCommit
        });
    }

    function fall(homeX, homeYAt) {
        falling = true;
        run({
            duration: 650, steps: 60, zeta: 0.45, omega: 20,
            startX: followerX, startY: followerY, endX: homeX, endY: homeYAt, startScale: followerScaleNow,
            stretch: 0, skew: 0, done: endFall
        });
    }

    function run(next) {
        next.extent = Settle.landingExtent(next.startX, next.startY, next.endX, next.endY,
                                           next.startScale, restScale, base());
        spring = next;
        // The lift shadow fades as the follower lands (340 ms ease-in).
        lift.restart();
        springFrame(0);
        frames.restart();
    }

    // On the frame clock, as the page's keyframes play on the document's.
    function springFrame(elapsed) {
        const s = spring;
        if (!s) return;
        const resp = sampledResponse(elapsed, s);
        followerX = s.endX + (s.startX - s.endX) * resp;
        followerY = s.endY + (s.startY - s.endY) * resp;
        followerScaleNow = restScale + (s.startScale - restScale) * resp;
        const stretch = s.stretch * resp;
        stretchX = 1 + stretch;
        stretchY = 1 - 0.72 * stretch;
        skew = s.skew * resp;
        settling = Settle.settleLevel(elapsed, s);
        if (elapsed >= s.duration) {
            frames.stop();
            spring = null;
            s.done();
        }
    }

    FrameAnimation {
        id: frames
        onTriggered: drag.springFrame(elapsedTime * 1000)
    }
    NumberAnimation {
        id: lift
        target: drag
        property: "liftShadow"
        to: 0
        duration: 340
        easing.type: Easing.Bezier
        easing.bezierCurve: [0.42, 0, 1, 1, 1, 1]
    }

    function finish() {
        frames.stop();
        spring = null;
        settling = 0;
        const key = dragKey;
        dragKey = "";
        icon = null;
        followerScaleNow = restScale;
        homeIndex = -1;
        targetIndex = -1;
        // The input region back to rest, then the host's hold released, in the
        // page's order.
        dock.publish();
        dock.send({ type: "reorderdrag", on: false });
        if (tileSet.launching[key] && !motion.running(key, "bounce")) motion.start(key, "bounce", tileSet.bounceName());
        // The arrangement is released: take what the canonical tiles say now.
        dock.applyTiles();
    }
    // The real icon reappears in its committed slot.
    function endCommit() {
        committing = false;
        finish();
    }
    // The real icon reappears at home; the row is already back.
    function endFall() {
        falling = false;
        finish();
    }

    // --- handoff ------------------------------------------------------------
    property int handoffFrames: 0
    function beginHandoff() {
        handoff = true;
        handoffFrames = 0;
        handoffClock.start();
    }
    FrameAnimation {
        id: handoffClock
        onTriggered: {
            drag.handoffFrames++;
            if (drag.handoffFrames >= 2) {
                stop();
                drag.handoff = false;
            }
        }
    }
}
