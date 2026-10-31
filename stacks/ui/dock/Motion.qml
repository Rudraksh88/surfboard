// The tiles' keyframe animations (docs/qml-dock-parity.md sections 10–12) on
// one frame clock: launch bounces, icon enter and exit, the pin flash. Each
// tile key has at most one animation per slot (`bounce`, `enter`, `exit`,
// `flash`). Like a CSS animation, one starts on the next frame, which shows
// its first keyframe. Finite ones report `finished` when they end; a bounce
// told to `linger` ends at its next cycle boundary, the rest pose.
//
// A `delay` (the startup springs' stagger) starts the clock that much later;
// `both` fills show the first keyframe meanwhile.
//
// The parity rig holds a named animation at a local time (`hold`), as the
// WebKit adapter pauses and seeks a CSS animation.
import QtQuick
import "lib/keyframes.mjs" as Keyframes

Item {
    id: motion

    // key → { slot → { name, start, until } }; reassigned on every change, so
    // tiles without animations re-evaluate only then.
    property var records: ({})
    // Frame time in ms, and a counter tiles with animations read per frame.
    property real now: 0
    property int tick: 0
    // Rig: { name, t } holds every animation of that name at local time t.
    property var hold: null

    signal finished(string key, string slot)

    function active(key) {
        return records[key] !== undefined;
    }

    function start(key, slot, name, delay) {
        const next = Object.assign({}, records);
        next[key] = Object.assign({}, next[key] || {});
        next[key][slot] = { name: name, start: NaN, delay: delay || 0, until: Infinity };
        records = next;
        run();
    }

    function stop(key, slot) {
        const entry = records[key];
        if (!entry || !entry[slot]) return;
        const next = Object.assign({}, records);
        const slots = Object.assign({}, entry);
        delete slots[slot];
        if (Object.keys(slots).length) next[key] = slots;
        else delete next[key];
        records = next;
    }

    // The animation names playing in `slot` on any tile.
    function names(slot) {
        const out = [];
        for (const key in records) {
            const record = records[key][slot];
            if (record && out.indexOf(record.name) < 0) out.push(record.name);
        }
        return out;
    }

    function running(key, slot) {
        const entry = records[key];
        return Boolean(entry && entry[slot]);
    }

    // Finish the current cycle, then stop (App.svelte bounceLinger).
    function linger(key, slot) {
        const record = (records[key] || {})[slot];
        if (!record) return;
        record.until = isNaN(record.start) ? 0 : Keyframes.nextBoundary(record.name, record.start, clockNow());
        if (record.until <= clockNow()) {
            stop(key, slot);
            finished(key, slot);
        }
    }

    // A new launch while the last one lingers: keep hopping.
    function unlinger(key, slot) {
        const record = (records[key] || {})[slot];
        if (record) record.until = Infinity;
    }

    // Local time of a record: the rig's hold wins.
    function localTime(record) {
        if (hold && hold.name === record.name) return hold.t;
        return isNaN(record.start) ? 0 : now - record.start;
    }

    // { bounce, flash, enter, exit } sampled for one tile; `vars` are its live
    // { rise, size }.
    function pose(key, vars) {
        const entry = records[key];
        if (!entry) return null;
        const out = {};
        for (const slot in entry) {
            const record = entry[slot];
            out[slot] = Keyframes.sample(record.name, localTime(record), vars);
        }
        return out;
    }

    // Rig adapter.
    function count(name) {
        let found = 0;
        for (const key in records)
            for (const slot in records[key])
                if (records[key][slot].name === name) found++;
        return found;
    }
    function release(name) {
        if (!hold || hold.name !== name) return;
        const t = hold.t;
        for (const key in records)
            for (const slot in records[key]) {
                const record = records[key][slot];
                if (record.name === name) record.start = now - t;
            }
        hold = null;
        run();
    }

    // --- clock (as Magnifier's: vsync time, advanced by wall time across a stop)
    property real clockBase: 0
    property real stoppedAt: 0
    function clockNow() {
        return frames.running ? now : now + (stoppedAt > 0 ? Math.max(0, Date.now() - stoppedAt) : 0);
    }
    function run() {
        if (frames.running) return;
        clockBase = clockNow();
        now = clockBase;
        frames.start();
        fallback.start();
    }
    FrameAnimation {
        id: frames
        onTriggered: motion.frame(motion.clockBase + frames.elapsedTime * 1000)
        onRunningChanged: if (!running) motion.stoppedAt = Date.now()
    }
    // Frames stop while the surface is not presented; endings must not wait.
    property real lastFrameWall: 0
    Timer {
        id: fallback
        interval: 250
        repeat: true
        onTriggered: {
            if (!frames.running) { stop(); return; }
            const gap = Date.now() - motion.lastFrameWall;
            if (gap > 200) motion.frame(motion.now + gap);
        }
    }

    function frame(time) {
        // Never backwards: a fallback step may run ahead of the frame clock.
        now = Math.max(now, time);
        lastFrameWall = Date.now();
        const done = [];
        for (const key in records) {
            for (const slot in records[key]) {
                const record = records[key][slot];
                if (isNaN(record.start)) {
                    record.start = now + record.delay;
                    continue;
                }
                if (hold && hold.name === record.name) continue;
                const t = now - record.start;
                const iterations = Keyframes.iterationsOf(record.name);
                if (now >= record.until || (isFinite(iterations) && t >= Keyframes.durationOf(record.name) * iterations))
                    done.push([key, slot]);
            }
        }
        for (const [key, slot] of done) {
            stop(key, slot);
            finished(key, slot);
        }
        tick++;
        if (Object.keys(records).length === 0 && !hold) {
            frames.stop();
            fallback.stop();
        }
    }
}
