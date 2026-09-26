const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const vm = require('node:vm');
const motion = vm.createContext({});
vm.runInContext(readFileSync(`${__dirname}/ui/SplitMotion.js`, 'utf8'), motion);

// The Grid header's actions: 44 px folder, 8 px gap, 260 px field, 100 px pill.
const g = { width: 312, pill: 100, size: 44, field: 260 };

// Step at `hz` for `seconds`, calling `visit(state, time)` after each frame.
function run(state, open, hz, seconds, visit) {
    const frames = Math.round(hz * seconds);
    for (let i = 1; i <= frames; i++) {
        motion.step(state, 1 / hz, open, g);
        if (visit) visit(state, i / hz);
    }
    return state;
}

test('resting shapes are exact: the pill closed, two capsules open, no neck', () => {
    const closed = motion.shapes(motion.create(false, g), g);
    assert.deepEqual([closed.folder.x, closed.folder.width, closed.field.x, closed.field.width], [212, 44, 212, 100]);
    const open = motion.shapes(motion.create(true, g), g);
    assert.deepEqual([open.folder.x, open.folder.width, open.field.x, open.field.width], [0, 44, 52, 260]);
    for (const shape of [closed, open]) {
        assert.equal(shape.blend, 0);
        assert.equal(shape.neckLeft.baseRadius + shape.neckRight.baseRadius, 0);
    }
});

test('opening overshoots a little, stretches a neck that snaps once, and settles', () => {
    const state = motion.create(false, g);
    let overshoot = 0, neckBeforeSnap = 0, neckAfterSettle = 0, snapTime = null, restTime = null;
    run(state, true, 120, 3, (s, t) => {
        overshoot = Math.max(overshoot, -s.folder);
        if (!s.snaps) neckBeforeSnap = Math.max(neckBeforeSnap, s.neck);
        else if (snapTime === null) snapTime = t;
        if (restTime === null && motion.atRest(s, true, g)) restTime = t;
        if (t > 0.8) neckAfterSettle = Math.max(neckAfterSettle, s.neck);
    });
    assert.ok(overshoot > 5 && overshoot < 30, `folder overshoot ${overshoot}`);
    assert.ok(neckBeforeSnap > 0.5, `neck before the snap ${neckBeforeSnap}`);
    assert.equal(state.snaps, 1);
    assert.ok(snapTime > 0.1 && snapTime < 0.5, `snap at ${snapTime}`);
    assert.equal(neckAfterSettle, 0);
    assert.ok(restTime !== null && restTime < 2.5, `rest at ${restTime}`);
    motion.settle(state, true, g);
    assert.deepEqual(motion.shapes(state, g).folder, motion.shapes(motion.create(true, g), g).folder);
});

test('closing grows the neck again as the capsules meet and settles on the pill', () => {
    const state = motion.create(true, g);
    let neck = 0;
    run(state, false, 120, 3, s => { neck = Math.max(neck, s.neck); });
    assert.ok(neck > 0.5, `merge neck ${neck}`);
    assert.ok(motion.atRest(state, false, g));
    assert.equal(motion.shapes(state, g).blend < 0.01, true);
});

test('reversing mid-flight settles on the new target without a second snap', () => {
    const state = motion.create(false, g);
    run(state, true, 120, 0.12);
    run(state, false, 120, 3);
    assert.ok(motion.atRest(state, false, g));
    assert.ok(state.snaps <= 1);
});

test('the motion does not depend on the frame rate', () => {
    for (const time of [0.1, 0.25, 0.5, 1]) {
        const a = run(motion.create(false, g), true, 60, time);
        const b = run(motion.create(false, g), true, 240, time);
        assert.ok(Math.abs(a.folder - b.folder) < 1, `folder at ${time}: ${a.folder} vs ${b.folder}`);
        assert.ok(Math.abs(a.neck - b.neck) < 0.08, `neck at ${time}: ${a.neck} vs ${b.neck}`);
    }
});

test('shapes stay finite and positive through a long stall and repeated toggles', () => {
    const state = motion.create(false, g);
    for (let i = 0; i < 12; i++) {
        run(state, i % 2 === 0, 60, 0.07 * (i % 3 + 1), s => {
            const shape = motion.shapes(s, g);
            for (const r of [shape.folder, shape.field])
                for (const v of [r.x, r.y, r.width, r.height]) assert.ok(Number.isFinite(v));
            for (const h of [shape.neckLeft, shape.neckRight])
                for (const v of [h.base, h.tip, h.baseRadius, h.tipRadius]) assert.ok(Number.isFinite(v) && v > -1e-9);
            assert.ok(shape.folder.width > 30 && shape.folder.height > 30 && shape.field.width > 90);
        });
    }
    motion.step(state, 0.05, true, g); // the frame clock clamps stalls to 50 ms
    assert.ok(Number.isFinite(state.folder));
});

// The neck, as drawn: waist radius, each half's reach from its base, the base
// radius, and the span between the capsule cap centres. It may only appear or
// vanish while collapsed into the folder capsule (no span) or hair-thin;
// while present, each measure changes only a little per 240 Hz step.
function neckOf(state) {
    const shape = motion.shapes(state, g);
    const from = shape.folder.x + shape.folder.height / 2, to = shape.field.x + shape.field.height / 2;
    return {
        present: shape.neckLeft.baseRadius > 0,
        waist: shape.neckLeft.tipRadius,
        leftReach: shape.neckLeft.tip - shape.neckLeft.base,
        rightReach: shape.neckRight.base - shape.neckRight.tip,
        base: shape.neckLeft.baseRadius,
        span: to - from,
        gapBetweenTips: shape.neckRight.tip - shape.neckLeft.tip,
    };
}
function checkStep(previous, now, worst) {
    if (previous.present && now.present) {
        for (const key of ['leftReach', 'rightReach', 'base'])
            worst[key] = Math.max(worst[key] || 0, Math.abs(now[key] - previous[key]));
    } else if (previous.present !== now.present) {
        const shown = previous.present ? previous : now;
        assert.ok(shown.span < 2 || shown.base < 0.5, `neck popped at span ${shown.span}, radius ${shown.base}`);
    }
}

test('opening parts the bridge only at a hair-thin waist, which never comes back', () => {
    const state = motion.create(false, g);
    let previous = neckOf(state), snapped = false, waistAtSnap = null, waistAfter = 0;
    const worst = {};
    run(state, true, 240, 1.5, s => {
        const now = neckOf(s);
        checkStep(previous, now, worst);
        if (s.snapped && !snapped) { snapped = true; waistAtSnap = previous.waist; }
        else if (snapped) waistAfter = Math.max(waistAfter, now.waist);
        previous = now;
    });
    assert.ok(snapped);
    assert.ok(waistAtSnap < 0.6, `waist at the snap ${waistAtSnap}`);
    assert.ok(waistAfter < 0.6, `waist after the snap ${waistAfter}`);
    // The halves follow the moving capsules (up to ~2000 px/s, 8 px per step)
    // and retract smoothly, never jumping as the old stubs did.
    assert.ok(worst.leftReach < 10 && worst.rightReach < 10, `reach steps ${worst.leftReach} ${worst.rightReach}`);
    assert.ok(worst.base < 3, `base step ${worst.base}`);
});

test('closing joins the halves only once their tips touch', () => {
    const state = motion.create(true, g);
    let previous = neckOf(state), joinedAt = null;
    const worst = {};
    run(state, false, 240, 1.5, s => {
        const now = neckOf(s);
        checkStep(previous, now, worst);
        if (joinedAt === null && now.present && now.waist > 0.6) joinedAt = now.gapBetweenTips;
        previous = now;
    });
    assert.ok(joinedAt !== null && joinedAt < 1.5, `tip gap as the waist forms ${joinedAt}`);
    assert.ok(worst.leftReach < 10 && worst.rightReach < 10, `reach steps ${worst.leftReach} ${worst.rightReach}`);
});
