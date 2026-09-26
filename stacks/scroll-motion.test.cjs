const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const vm = require('node:vm');
const motion = vm.createContext({});
vm.runInContext(readFileSync(`${__dirname}/ui/ScrollMotion.js`, 'utf8'), motion);

// A Grid of nine rows in a 711 px viewport.
const b = { lo: 0, hi: 1300 };
const begin = 1, update = 2, end = 3, none = 0;

// A touchpad gesture: `deltas` (Qt signs: positive scrolls towards the top)
// at `hz` from time t, then ScrollEnd `pause` s after the last one.
function swipe(s, deltas, hz = 120, t = 0, pause = 0.004) {
    motion.wheel(s, { phase: begin }, b, t);
    for (const pixel of deltas) {
        t += 1 / hz;
        motion.wheel(s, { phase: update, pixel }, b, t);
    }
    motion.wheel(s, { phase: end }, b, t + pause);
    return s;
}

function notch(s, clicks, lines = 3) {
    return motion.wheel(s, { phase: none, angle: 120 * clicks, lines }, b, 0);
}

// Step at `hz` until at rest (or `seconds`), calling `visit(y, t)` per frame.
function settle(s, hz = 60, seconds = 3, visit) {
    for (let i = 1; i <= hz * seconds && motion.moving(s); i++) {
        motion.step(s, 1 / hz, b);
        if (visit) visit(s.y, i / hz);
    }
    return s;
}

test('a touchpad moves the content with the fingers inside the bounds', () => {
    const s = motion.create(500);
    motion.wheel(s, { phase: begin }, b, 0);
    motion.wheel(s, { phase: update, pixel: -40 }, b, 0.01);
    motion.wheel(s, { phase: update, pixel: 15 }, b, 0.02);
    assert.equal(s.y, 525);
});

test('past an end the content follows ever less, then springs back exactly', () => {
    const s = motion.create(0);
    const shown = [];
    motion.wheel(s, { phase: begin }, b, 0);
    for (let i = 1; i <= 40; i++) {
        motion.wheel(s, { phase: update, pixel: 10 }, b, i / 120);
        shown.push(-s.y);
    }
    // 400 px pulled shows as a rubber band: less each step, well short of it.
    for (let i = 1; i < shown.length; i++) {
        assert.ok(shown[i] > shown[i - 1]);
        assert.ok(shown[i] - shown[i - 1] <= shown[i - 1] - (shown[i - 2] ?? 0) + 1e-9);
    }
    // It tightens towards 130 px: 400 px pulled shows well short of that.
    assert.ok(shown.at(-1) > 60 && shown.at(-1) < 100, `400 px pulled shows ${shown.at(-1)}`);
    motion.wheel(s, { phase: end }, b, 40 / 120 + 0.004);
    let crossed = false;
    settle(s, 60, 3, y => { crossed = crossed || y > 0.01; });
    assert.equal(crossed, false, 'the spring back does not overshoot into the content');
    assert.equal(s.y, 0);
    assert.equal(s.mode, 'idle');
});

test('a quick release carries on with momentum and stops inside the bounds', () => {
    const s = swipe(motion.create(300), Array(6).fill(-12));   // 1440 px/s downwards
    assert.equal(s.mode, 'fling');
    const from = s.y;
    settle(s);
    assert.equal(s.mode, 'idle');
    // About speed x time constant further on.
    assert.ok(s.y - from > 400 && s.y - from < 700, `coasted ${s.y - from}`);
    assert.ok(s.y > b.lo && s.y < b.hi);
});

test('resting the fingers before lifting them releases without momentum', () => {
    const s = swipe(motion.create(300), Array(6).fill(-12), 120, 0, 0.2);
    assert.equal(s.mode, 'idle');
});

test('a flick keeps its momentum through the lift, and a faster one coasts further', () => {
    // A touchpad reports the lift a few frames after the fingers last moved.
    const coast = pixel => {
        const s = swipe(motion.create(200), Array(12).fill(pixel), 125, 0, 0.06);
        assert.equal(s.mode, 'fling');
        const from = s.y;
        settle(s);
        return s.y - from;
    };
    const slow = coast(-6), fast = coast(-14);
    assert.ok(slow > 60, `slow flick coasted ${slow}`);
    assert.ok(fast > 2 * slow, `fast flick coasted ${fast} against ${slow}`);
});

test('momentum running into an end bounces past it and settles exactly on it', () => {
    for (const [from, pixel, bound] of [[1150, -30, b.hi], [150, 30, b.lo]]) {
        const s = swipe(motion.create(from), Array(8).fill(pixel));
        let furthest = 0;
        settle(s, 60, 3, y => { furthest = Math.max(furthest, Math.abs(y - bound) * (y > b.hi || y < b.lo ? 1 : 0)); });
        assert.ok(furthest > 20 && furthest < 90, `bounced ${furthest} past ${bound}`);
        assert.equal(s.y, bound);
        assert.equal(s.mode, 'idle');
    }
});

test('a wheel notch eases a few lines and repeated notches add up', () => {
    const s = motion.create(0);
    notch(s, -1);
    settle(s);
    assert.equal(s.y, 72);
    notch(s, -1);
    notch(s, -1);   // before the first settles
    settle(s);
    assert.equal(s.y, 216);
    notch(s, 2, 1);
    settle(s);
    assert.equal(s.y, 168);
});

test('notches pushing past an end stretch a smooth rubber band that springs back once they stop', () => {
    const s = motion.create(0);
    const path = [];
    let time = 0;
    for (let frame = 1; frame <= 90; frame++) {
        time = frame / 60;
        // Eight notches 40 ms apart, as a quickly spun wheel sends them.
        if (frame % 2 === 1 && frame <= 16) notch(s, 1);
        motion.step(s, 1 / 60, b);
        path.push(s.y);
    }
    const lowest = Math.min(...path), turn = path.indexOf(lowest);
    // Stretching: the content only moves outwards, without steps back.
    for (let i = 1; i <= turn; i++) assert.ok(path[i] <= path[i - 1] + 1e-9, `stretch reverses at ${i}`);
    // Past the last notch it holds briefly, then returns without crossing in.
    assert.ok(turn > 16 && lowest < -40 && lowest > -120, `stretched to ${lowest} at ${turn}`);
    for (let i = turn + 1; i < path.length; i++) {
        assert.ok(path[i] >= path[i - 1] - 1e-9 && path[i] <= 1e-9, `return wavers at ${i}: ${path[i]}`);
    }
    settle(s);
    assert.equal(s.y, 0);
});

test('each further notch past an end stretches the wheel band less, within a limit', () => {
    // A spun wheel's peak stretch past the top after n notches 33 ms apart.
    const peakAfter = n => {
        const s = motion.create(0);
        let lowest = 0;
        for (let frame = 1; frame <= 2 * n + 90; frame++) {
            if (frame % 2 === 1 && frame <= 2 * n) notch(s, 1);
            motion.step(s, 1 / 60, b);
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
        settle(s, 60, 3, y => { furthest = Math.max(furthest, y < b.lo ? b.lo - y : y > b.hi ? y - b.hi : 0); });
        assert.ok(furthest > 3 && furthest < 25, `bumped ${furthest} past ${bound} from ${from}`);
        assert.equal(s.y, bound);
    }
});

test('the motion does not depend on the frame rate', () => {
    for (const make of [() => swipe(motion.create(1150), Array(8).fill(-30)),
                        () => notch(motion.create(0), 1),
                        () => swipe(motion.create(300), Array(6).fill(-12))]) {
        const a = make(), c = make();
        for (const time of [0.05, 0.1, 0.2, 0.4]) {
            while (a.clock === undefined || a.clock < time - 1e-9) { motion.step(a, 1 / 60, b); a.clock = (a.clock || 0) + 1 / 60; }
            while (c.clock === undefined || c.clock < time - 1e-9) { motion.step(c, 1 / 240, b); c.clock = (c.clock || 0) + 1 / 240; }
            assert.ok(Math.abs(a.y - c.y) < 1, `at ${time}: ${a.y} vs ${c.y}`);
        }
    }
});

test('touching the pad mid-bounce picks the content up where it is', () => {
    const s = swipe(motion.create(1150), Array(8).fill(-30));
    for (let i = 0; i < 4; i++) motion.step(s, 1 / 60, b);
    const y = s.y;
    assert.ok(y > b.hi);
    motion.wheel(s, { phase: begin }, b, 1);
    motion.wheel(s, { phase: update, pixel: 0.0001 }, b, 1.01);
    assert.ok(Math.abs(s.y - y) < 0.01, `${y} -> ${s.y}`);
    motion.wheel(s, { phase: end }, b, 1.3);
    settle(s);
    assert.equal(s.y, b.hi);
});

test('bounds shrinking under a moving scroll settle inside the new ones', () => {
    const s = notch(motion.create(1200), -1);
    motion.step(s, 1 / 60, b);
    const narrow = { lo: 0, hi: 400 };
    for (let i = 0; i < 240 && motion.moving(s); i++) motion.step(s, 1 / 60, narrow);
    assert.equal(s.y, 400);
});

test('a programmatic scroll stops any motion', () => {
    const s = swipe(motion.create(300), Array(6).fill(-12));
    motion.jump(s, 50);
    assert.equal(motion.moving(s), false);
    assert.equal(s.y, 50);
    notch(s, -1);
    settle(s);
    assert.equal(s.y, 122);
});
