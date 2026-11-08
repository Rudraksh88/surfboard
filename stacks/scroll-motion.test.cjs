const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const vm = require('node:vm');
const motion = vm.createContext({});
vm.runInContext(readFileSync(`${__dirname}/native/ScrollMotion.js`, 'utf8'), motion);

// A Grid of nine rows in a 711 px viewport, and a list long enough that
// momentum runs out before its end.
const b = { lo: 0, hi: 1300 };
const long = { lo: 0, hi: 1e7 };
const begin = 1, update = 2, end = 3, none = 0;

// Plays events [time, event] (handled 2 ms after their time) against frames
// at `hz` from the first event until `until`, as the dock does. Returns the
// frames: { t, y, mode }.
function play(s, events, { hz = 120, until, bounds = b } = {}) {
    const frames = [];
    const last = events.length ? events[events.length - 1][0] : 0;
    let i = 0, f = Math.ceil(((events.length ? events[0][0] : 0) + 0.002) * hz);
    for (; f / hz <= (until ?? last + 3); f++) {
        const t = f / hz;
        while (i < events.length && events[i][0] + 0.002 <= t) {
            motion.wheel(s, events[i][1], bounds, events[i][0], events[i][0] + 0.002);
            i++;
        }
        if (motion.moving(s)) motion.frame(s, bounds, t);
        frames.push({ t, y: s.y, mode: s.mode });
    }
    return frames;
}

// A touchpad gesture from time t: `deltas` (Qt signs: positive scrolls towards
// the top) every `interval`, the lift `gap` after the last, as Qt Wayland
// sends it (ScrollBegin and ScrollEnd twice).
function gesture(t, deltas, { interval = 0.008, gap = 0.015 } = {}) {
    const events = [[t, { phase: begin }], [t, { phase: begin }]];
    deltas.forEach((pixel, i) => events.push([t + i * interval, { phase: update, pixel }]));
    const lift = t + (deltas.length - 1) * interval + gap;
    events.push([lift, { phase: end }], [lift, { phase: end }]);
    return events;
}

// Fingers speeding up until they lift, as recorded live (px per event).
const flick = scale => [12, 16, 20, 26, 32, 38, 44].map(d => -d * scale);

function speeds(frames, hz = 120) {
    return frames.map((f, i) => i ? (f.y - frames[i - 1].y) * hz : 0);
}

function notch(s, clicks, lines = 3, t = 0) {
    return motion.wheel(s, { phase: none, angle: 120 * clicks, lines }, b, t, t);
}

// Frames at `hz` from `t` until at rest (or `seconds`).
function settle(s, { hz = 60, seconds = 3, t = 0, bounds = b, visit } = {}) {
    for (let i = 1; i <= hz * seconds && motion.moving(s); i++) {
        motion.frame(s, bounds, t + i / hz);
        if (visit) visit(s.y, i / hz);
    }
    return s;
}

// ------------------------------------------------------------- touchpad

test('frames draw the fingers\' path evenly between their events', () => {
    // 10 px every 8 ms at 125 Hz against a 120 Hz display: frames would take
    // one event, or now and then two, moved per event.
    const s = motion.create(500);
    const frames = play(s, gesture(0, Array(60).fill(-10)), { until: 0.4, bounds: long });
    const steady = speeds(frames).slice(12, 40);
    const lo = Math.min(...steady), hi = Math.max(...steady);
    assert.ok(hi / lo < 1.03, `frame speeds ${lo}..${hi}`);
});

test('drags move the content about twice as far, and faster fingers always move it faster', () => {
    // The content's speed against the fingers' in the middle of a steady drag.
    const ratio = perEvent => {
        const s = motion.create(500);
        const v = speeds(play(s, gesture(0, Array(60).fill(-perEvent)), { until: 0.4, bounds: long }));
        return v[30] / (perEvent / 0.008);
    };
    const slow = ratio(2), drag = ratio(8), fast = ratio(30);
    assert.ok(slow > 1.6 && slow < 2.1, `slow drag ${slow}`);
    assert.ok(drag > 2.1 && drag < 2.6, `drag ${drag}`);
    // At flick speeds the drag term is gone: 30 px every 8 ms gains as before.
    assert.ok(Math.abs(fast - (1 + Math.pow(3750 / 4500, 0.8))) < 0.05, `flick ${fast}`);
    let previous = 0;
    for (let speed = 0; speed <= 12000; speed += 10) {
        assert.ok(motion.gain(speed) * speed >= previous - 1e-9, `content slower at ${speed} px/s`);
        previous = motion.gain(speed) * speed;
    }
});

test('a flick leaves at the content\'s speed: no hitch, whatever the lift gap', () => {
    const run = gap => {
        const s = motion.create(200);
        const frames = play(s, gesture(0, flick(1), { gap }), { until: 0.4, bounds: long });
        return { s, frames, v: speeds(frames) };
    };
    const quick = run(0.006), late = run(0.045);
    // Through the lift the content neither stops nor jumps: from the frame
    // drawing the last movement it catches up with the fingers' speed, then
    // each frame's speed within 6 % of the one before.
    for (const { frames, v } of [quick, late]) {
        const lastMove = frames.findIndex(f => f.t >= 6 * 0.008 + motion.renderDelay);
        let i = lastMove;
        for (; v[i + 1] > v[i]; i++) assert.ok(v[i + 1] < 1.2 * v[i], `frame ${i + 1}: ${v[i]} -> ${v[i + 1]}`);
        assert.ok(i - lastMove <= 3, `still speeding up ${i - lastMove} frames on`);
        for (const end = i + 20; i < end; i++) {
            assert.ok(Math.abs(v[i + 1] - v[i]) < 0.06 * Math.abs(v[i]), `frame ${i + 1}: ${v[i]} -> ${v[i + 1]}`);
        }
    }
    assert.ok(Math.abs(quick.s.y - late.s.y) < 1, `${quick.s.y} vs ${late.s.y}`);
});

test('fingers slowing to rest stop the content, and a rested lift throws nothing', () => {
    // A drag that slows to a stop, fingers left on the pad.
    const slowing = [-12, -12, -11, -10, -9, -7, -5, -3, -2, -1, -1];
    const s = motion.create(300);
    const frames = play(s, gesture(0, slowing, { gap: 0.5 }), { until: 0.5, bounds: long });
    const atLastMove = frames.find(f => f.t >= 10 * 0.008 + motion.renderDelay).y;
    assert.ok(s.y - atLastMove < 10, `slid ${s.y - atLastMove} after the fingers stopped`);
    assert.ok(Math.abs(speeds(frames).at(-1)) < 1);
    const y = s.y;
    play(s, [[0.58, { phase: end }]], { until: 1.5, bounds: long });
    assert.ok(Math.abs(s.y - y) < 1, `moved ${s.y - y} after a rested lift`);
    assert.equal(s.mode, 'idle');
});

test('fingers stopping dead after a flick still brake the content quickly', () => {
    const s = motion.create(300);
    const frames = play(s, gesture(0, flick(1), { gap: 0.6 }), { until: 0.45, bounds: long });
    assert.ok(Math.abs(speeds(frames).at(-1)) < 20, `still moving at ${speeds(frames).at(-1)}`);
});

test('a flick twice as fast goes at least twice as far', () => {
    const travel = scale => {
        const s = motion.create(0);
        play(s, gesture(0, flick(scale)), { bounds: long, until: 4 });
        return s.y;
    };
    // Lifting at about 3,500 and 7,000 px/s, as gentle and hard flicks did live.
    const gentle = travel(0.65), hard = travel(1.3);
    assert.ok(hard > 2 * gentle, `hard ${hard} against gentle ${gentle}`);
});

test('a flick while momentum runs adds to it without slowing the content', () => {
    const s = motion.create(0);
    const first = play(s, gesture(0, flick(1)), { bounds: long, until: 0.35 });
    const before = speeds(first).at(-1);
    assert.ok(before > 1000, `still moving at ${before}`);
    const second = play(s, gesture(0.35, flick(1)), { bounds: long, until: 0.5 });
    const v = speeds([first.at(-1), ...second]);
    assert.ok(Math.min(...v.slice(1)) > 0.95 * before, `slowed to ${Math.min(...v.slice(1))} from ${before}`);
    const alone = motion.create(0);
    play(alone, gesture(0, flick(1)), { bounds: long, until: 0.15 });
    assert.ok(s.thrown.v > alone.thrown.v + 0.8 * before || s.thrown.v === motion.maxFling,
              `${s.thrown.v} against ${alone.thrown.v} alone`);
});

test('flicks add up to a limit', () => {
    const s = motion.create(0);
    const thrown = [];
    for (let i = 0; i < 8; i++) {
        play(s, gesture(i * 0.25, flick(0.8)), { bounds: long, until: (i + 1) * 0.25 });
        thrown.push(Math.round(s.thrown.v));
    }
    // Each adds to what remains: about 1.7 times a lone flick at this pace.
    assert.ok(thrown[2] > 1.4 * thrown[0] && thrown.at(-1) > 1.6 * thrown[0], `${thrown}`);
    assert.ok(thrown.every(v => v <= motion.maxFling), `${thrown}`);
    // Hard ones reach the limit and stay there.
    for (let i = 8; i < 12; i++) play(s, gesture(i * 0.25, flick(1.5)), { bounds: long, until: (i + 1) * 0.25 });
    assert.equal(s.thrown.v, motion.maxFling);
});

test('a flick against the momentum turns it around smoothly', () => {
    const s = motion.create(5000);
    const first = play(s, gesture(0, flick(1)), { bounds: long, until: 0.3 });
    const turn = play(s, gesture(0.3, flick(-1)), { bounds: long, until: 0.6 });
    const v = speeds([first.at(-1), ...turn]).slice(1);
    assert.ok(v[0] > 1000 && v.at(-1) < -3000, `${v[0]} -> ${v.at(-1)}`);
    // No frame stops dead or leaps: speed changes under 3,000 px/s a frame.
    for (let i = 1; i < v.length; i++) assert.ok(Math.abs(v[i] - v[i - 1]) < 3000, `frame ${i}: ${v[i - 1]} -> ${v[i]}`);
    // and it turns within 60 ms of the fingers moving back
    const turned = v.findIndex(x => x < 0);
    assert.ok(turn[turned].t - 0.3 < 0.06, `turned at ${turn[turned].t - 0.3}`);
});

test('fingers holding still under momentum brake it', () => {
    const s = motion.create(300);
    play(s, gesture(0, flick(1)), { bounds: long, until: 0.25 });
    // A small movement, then the fingers rest without lifting.
    const frames = play(s, [[0.25, { phase: begin }], [0.25, { phase: update, pixel: -2 }]], { bounds: long, until: 0.6 });
    const v = speeds(frames);
    assert.ok(Math.abs(v.at(-1)) < 20, `still moving at ${v.at(-1)}`);
});

test('past an end the content follows ever less, then springs back exactly', () => {
    const s = motion.create(0);
    const events = gesture(0, Array(40).fill(10), { gap: 0.01 });
    const frames = play(s, events.slice(0, -2), { until: 0.33 });
    const shown = frames.filter(f => f.mode === 'touch').map(f => -f.y);
    for (let i = 1; i < shown.length; i++) assert.ok(shown[i] >= shown[i - 1] - 1e-9, `band reverses at ${i}`);
    assert.ok(shown.at(-1) > 60 && shown.at(-1) < 115, `pulled to ${shown.at(-1)}`);
    let crossed = false;
    play(s, events.slice(-2), { until: 3.5 }).forEach(f => { crossed = crossed || f.y > 0.01; });
    assert.equal(crossed, false, 'the spring back does not overshoot into the content');
    assert.equal(s.y, 0);
    assert.equal(s.mode, 'idle');
});

test('momentum running into an end bounces past it and settles exactly on it', () => {
    // The fingers stay in range; their momentum runs into the end.
    for (const [from, pixel, bound] of [[700, -30, b.hi], [600, 30, b.lo]]) {
        const s = motion.create(from);
        let furthest = 0;
        play(s, gesture(0, Array(8).fill(pixel))).forEach(f => {
            furthest = Math.max(furthest, f.y > b.hi ? f.y - b.hi : f.y < b.lo ? b.lo - f.y : 0);
        });
        assert.ok(furthest > 20 && furthest < 90, `bounced ${furthest} past ${bound}`);
        assert.equal(s.y, bound);
        assert.equal(s.mode, 'idle');
    }
});

test('the motion does not depend on the frame rate', () => {
    for (const events of [gesture(0, flick(1)), gesture(0, Array(30).fill(-12), { gap: 0.3 }),
                          [...gesture(0, flick(1)), ...gesture(0.3, flick(1))]]) {
        const at = hz => {
            const s = motion.create(300);
            const frames = play(s, events, { hz, until: 0.8, bounds: long });
            return [0.1, 0.2, 0.4, 0.8].map(t => frames.find(f => f.t >= t - 1e-9).y);
        };
        const a = at(60), c = at(240);
        a.forEach((y, i) => assert.ok(Math.abs(y - c[i]) < 3, `${y} vs ${c[i]}`));
    }
});

test('events handled late keep their spacing', () => {
    // A busy GUI thread handles the whole flick 40 ms after it was made.
    const late = motion.create(300), onTime = motion.create(300);
    const events = gesture(0, flick(1));
    for (const [t, e] of events) motion.wheel(late, e, long, t, 0.1);
    for (let f = 13; f <= 30; f++) motion.frame(late, long, f / 120);
    play(onTime, events, { bounds: long, until: 0.25 });
    // (within the frames' phase against the shifted path)
    assert.ok(Math.abs(late.thrown.v - onTime.thrown.v) < 0.03 * onTime.thrown.v,
              `${late.thrown.v} late against ${onTime.thrown.v}`);
});

test('Qt\'s doubled ScrollBegin and ScrollEnd change nothing', () => {
    const doubled = motion.create(300), once = motion.create(300);
    play(doubled, gesture(0, flick(1)), { bounds: long, until: 0.2 });
    play(once, gesture(0, flick(1)).filter((e, i, all) => i !== 1 && i !== all.length - 1), { bounds: long, until: 0.2 });
    assert.equal(doubled.y, once.y);
});

test('a recorded flick: no stall from touch to rest', () => {
    // A normal flick as Qt Wayland delivered it (2026-11-08): deltas and their
    // times in ms.
    const deltas = [-26, -30, -33, -34, -35, -38, -36, -40, -43, -45, -37];
    const times = [0, 8, 15, 23, 31, 38, 46, 54, 61, 69, 76];
    const events = [[0, { phase: begin }], [0, { phase: begin }],
                    ...deltas.map((pixel, i) => [times[i] / 1000, { phase: update, pixel }]),
                    [0.111, { phase: end }], [0.111, { phase: end }]];
    const s = motion.create(0);
    const v = speeds(play(s, events, { bounds: long, until: 3 }));
    const peak = v.indexOf(Math.max(...v));
    for (let i = peak + 1; i < v.length && v[i - 1] > 50; i++) {
        assert.ok(v[i] > 0.85 * v[i - 1], `frame ${i}: ${v[i - 1]} -> ${v[i]}`);
    }
    assert.equal(s.mode, 'idle');
});

// ------------------------------------------------------------- wheel

test('a wheel notch eases a few lines and repeated notches add up', () => {
    const s = motion.create(0);
    notch(s, -1);
    settle(s);
    assert.equal(s.y, 72);
    notch(s, -1, 3, 3);
    notch(s, -1, 3, 3);
    settle(s, { t: 3 });
    assert.equal(s.y, 216);
    notch(s, 2, 1, 6);
    settle(s, { t: 6 });
    assert.equal(s.y, 168);
});

test('notches pushing past an end stretch a smooth rubber band that springs back once they stop', () => {
    const s = motion.create(0);
    const path = [];
    for (let frame = 1; frame <= 90; frame++) {
        const t = frame / 60;
        // Eight notches 33 ms apart, as a quickly spun wheel sends them.
        if (frame % 2 === 1 && frame <= 16) notch(s, 1, 3, t);
        motion.frame(s, b, t);
        path.push(s.y);
    }
    const lowest = Math.min(...path), turn = path.indexOf(lowest);
    for (let i = 1; i <= turn; i++) assert.ok(path[i] <= path[i - 1] + 1e-9, `stretch reverses at ${i}`);
    assert.ok(turn > 16 && lowest < -40 && lowest > -120, `stretched to ${lowest} at ${turn}`);
    for (let i = turn + 1; i < path.length; i++) {
        assert.ok(path[i] >= path[i - 1] - 1e-9 && path[i] <= 1e-9, `return wavers at ${i}: ${path[i]}`);
    }
    settle(s, { t: 1.5 });
    assert.equal(s.y, 0);
});

test('each further notch past an end stretches the wheel band less, within a limit', () => {
    const peakAfter = n => {
        const s = motion.create(0);
        let lowest = 0;
        for (let frame = 1; frame <= 2 * n + 90; frame++) {
            const t = frame / 60;
            if (frame % 2 === 1 && frame <= 2 * n) notch(s, 1, 3, t);
            motion.frame(s, b, t);
            lowest = Math.min(lowest, s.y);
        }
        return -lowest;
    };
    const counts = [1, 2, 4, 8, 16], peaks = counts.map(peakAfter);
    let previous = Infinity;
    for (let i = 1; i < peaks.length; i++) {
        const perNotch = (peaks[i] - peaks[i - 1]) / (counts[i] - counts[i - 1]);
        assert.ok(perNotch > 0 && perNotch < 0.85 * previous, `stretch per further notch: ${peaks}`);
        previous = perNotch;
    }
    assert.ok(peakAfter(40) < 120, `forty notches stretch ${peakAfter(40)}`);
});

test('a wheel notch past an end bumps a little past it and settles back', () => {
    for (const [from, clicks, bound] of [[0, 1, b.lo], [1300, -1, b.hi], [1270, -1, b.hi]]) {
        const s = notch(motion.create(from), clicks);
        let furthest = 0;
        settle(s, { visit: y => { furthest = Math.max(furthest, y < b.lo ? b.lo - y : y > b.hi ? y - b.hi : 0); } });
        assert.ok(furthest > 3 && furthest < 25, `bumped ${furthest} past ${bound} from ${from}`);
        assert.equal(s.y, bound);
    }
});

test('a notch stops momentum, and bounds shrinking under a moving scroll settle inside them', () => {
    const s = motion.create(300);
    play(s, gesture(0, flick(1)), { bounds: long, until: 0.1 });
    assert.equal(s.mode, 'coast');
    notch(s, -1, 3, 0.1);
    assert.equal(s.v, 0);
    settle(s, { t: 0.1, bounds: { lo: 0, hi: 400 } });
    assert.equal(s.y, 400);
});

test('a glide eases to its target and the goal reads it', () => {
    const s = motion.create(300);
    play(s, gesture(0, flick(1)), { bounds: long, until: 0.1 });
    motion.glide(s, 100, b, 0.1);
    assert.equal(motion.goal(s), 100);
    settle(s, { t: 0.1 });
    assert.equal(s.y, 100);
    motion.glide(s, 5000, b, 3.1);
    assert.equal(motion.goal(s), b.hi);
    settle(s, { t: 3.1 });
    assert.equal(s.y, b.hi);
});

test('a programmatic scroll stops any motion', () => {
    const s = motion.create(300);
    play(s, gesture(0, flick(1)), { bounds: long, until: 0.1 });
    motion.jump(s, 50);
    assert.equal(motion.moving(s), false);
    assert.equal(s.y, 50);
    notch(s, -1, 3, 1);
    settle(s, { t: 1 });
    assert.equal(s.y, 122);
});
