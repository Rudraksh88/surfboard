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

// The outline, from a JS copy of glassblob.frag's distance field (p-norm
// capsules, the fillet-arc bridge, melting into the field blend).
const exponent = -1 / Math.log2(0.5 + 0.375 * 0.6073);
function capsuleDistance(px, py, r) {
    const hx = r.width / 2, hy = r.height / 2, rad = Math.min(hx, hy);
    const qx = Math.abs(px - r.x - hx) - hx + rad, qy = Math.abs(py - r.y - hy) - hy + rad;
    const ox = Math.max(qx, 0), oy = Math.max(qy, 0);
    const corner = ox === 0 && oy === 0 ? 0 : Math.pow(Math.pow(ox, exponent) + Math.pow(oy, exponent), 1 / exponent);
    return corner + Math.min(Math.max(qx, qy), 0) - rad;
}
function bridgeDistance(b, cy, px, py) {
    if (!(b.radius > 0)) return 1e5;
    const qy = Math.abs(py - cy), vx = px - b.x, vy = qy - b.height;
    const cross = (ax, ay, bx, by) => ax * by - ay * bx;
    if (cross(b.x1 - b.x, -b.height, vx, vy) < 0 || cross(vx, vy, b.x2 - b.x, -b.height) < 0) return 1e5;
    return b.radius - Math.hypot(vx, vy);
}
function smoothUnion(a, b, k) {
    const h = Math.max(k - Math.abs(a - b), 0) / k;
    return Math.min(a, b) - h * h * k / 4;
}
function outlineDistance(shape, px, py) {
    const a = capsuleDistance(px, py, shape.folder), b = capsuleDistance(px, py, shape.field);
    const d = Math.min(a, b, bridgeDistance(shape.bridge, shape.neckY, px, py));
    if (!(shape.melt > 0)) return d;
    let field = shape.meltRadius > 0 ? smoothUnion(a, b, shape.meltRadius) : Math.min(a, b);
    field = Math.max(field, Math.abs(py - shape.neckY) - Math.max(shape.folder.height, shape.field.height) / 2);
    return d + (field - d) * shape.melt;
}
// How far the outline rises above the capsules' top line between their
// facing cap centres (sphere-traced down each column).
function rise(shape) {
    const x0 = shape.folder.x + shape.folder.width / 2, x1 = shape.field.x + shape.field.height / 2;
    const top = Math.min(shape.folder.y, shape.field.y);
    let worst = -Infinity;
    for (let x = Math.min(x0, x1); x <= Math.max(x0, x1); x += 0.5) {
        let y = top - 6;
        for (let i = 0; i < 200 && y < 22; i++) {
            const d = outlineDistance(shape, x, y);
            if (d <= 0.01) { worst = Math.max(worst, top - y); break; }
            y += Math.max(d * 0.9, 0.01);
        }
    }
    return worst;
}

// The facing tip's radius of curvature on the folder side, from where the
// outline crosses the centre line and one px off it.
function tipRadius(shape) {
    const b = shape.bridge, cy = shape.neckY, mid = (b.x1 + b.x2) / 2;
    const edge = y => {
        let lo = b.x1, hi = mid;
        if (outlineDistance(shape, lo, y) > 0 || outlineDistance(shape, hi, y) <= 0) return null;
        for (let i = 0; i < 40; i++) {
            const m = (lo + hi) / 2;
            if (outlineDistance(shape, m, y) <= 0) lo = m; else hi = m;
        }
        return lo;
    };
    const x0 = edge(cy), x1 = edge(cy - 1);
    if (x0 === null || x1 === null || x0 <= x1) return Infinity;
    return ((x0 - x1) ** 2 + 1) / (2 * (x0 - x1));
}

// The drawn waist: the outline's least half-height between the caps, or,
// parted, minus how far outside the centre line lies there.
function drawnWaist(shape) {
    const b = shape.bridge, cy = shape.neckY;
    const r1 = Math.min(shape.folder.width, shape.folder.height) / 2;
    const r2 = Math.min(shape.field.width, shape.field.height) / 2;
    // Apart, across the gap; overlapping, between the cap centres.
    const apart = b.x2 - b.x1 > r1 + r2;
    const left = apart ? b.x1 + r1 - 1 : b.x1, right = apart ? b.x2 - r2 + 1 : b.x2;
    let least = Infinity;
    for (let i = 0; i <= 24; i++) {
        const x = left + (right - left) * i / 24;
        const centre = outlineDistance(shape, x, cy);
        if (centre > 0) { least = Math.min(least, -centre); continue; }
        let lo = 0, hi = cy + 2;
        for (let j = 0; j < 30; j++) {
            const m = (lo + hi) / 2;
            if (outlineDistance(shape, x, cy - m) <= 0) lo = m; else hi = m;
        }
        least = Math.min(least, lo);
    }
    return least;
}

// The facing caps' overlap (negative) or gap, as the bridge sees them.
function capGap(shape) {
    const r1 = Math.min(shape.folder.width, shape.folder.height) / 2;
    const r2 = Math.min(shape.field.width, shape.field.height) / 2;
    const x1 = shape.folder.x + shape.folder.width - r1, x2 = shape.field.x + r2;
    return { gap: x2 - x1 - r1 - r2, span: x2 - x1 };
}

test('resting shapes are exact: the pill closed, two capsules open, no bridge', () => {
    const closed = motion.shapes(motion.create(false, g), g);
    assert.deepEqual([closed.folder.x, closed.folder.width, closed.field.x, closed.field.width], [212, 44, 212, 100]);
    const open = motion.shapes(motion.create(true, g), g);
    assert.deepEqual([open.folder.x, open.folder.width, open.field.x, open.field.width], [0, 44, 52, 260]);
    for (const shape of [closed, open]) assert.equal(shape.bridge.radius, 0);
});

test('opening overshoots a little, parts the bridge once and settles', () => {
    const state = motion.create(false, g);
    let overshoot = 0, bridgeAfterSettle = 0, snapTime = null, restTime = null;
    run(state, true, 120, 3, (s, t) => {
        overshoot = Math.max(overshoot, -s.folder);
        if (s.snaps && snapTime === null) snapTime = t;
        if (restTime === null && motion.atRest(s, true, g)) restTime = t;
        if (t > 0.8) bridgeAfterSettle = Math.max(bridgeAfterSettle, motion.shapes(s, g).bridge.radius);
    });
    assert.ok(overshoot > 5 && overshoot < 30, `folder overshoot ${overshoot}`);
    assert.equal(state.snaps, 1);
    assert.ok(snapTime > 0.15 && snapTime < 0.4, `snap at ${snapTime}`);
    assert.equal(bridgeAfterSettle, 0);
    assert.ok(restTime !== null && restTime < 2.5, `rest at ${restTime}`);
    motion.settle(state, true, g);
    assert.deepEqual(motion.shapes(state, g).folder, motion.shapes(motion.create(true, g), g).folder);
});

test('closing joins the capsules again and settles on the pill', () => {
    const state = motion.create(true, g);
    let joined = false;
    run(state, false, 120, 3, s => { joined = joined || motion.shapes(s, g).waist > 5; });
    assert.ok(joined);
    assert.ok(motion.atRest(state, false, g));
    assert.equal(motion.shapes(state, g).bridge.radius, 0);
});

test('reversing mid-flight settles on the new target without a second snap', () => {
    for (const time of [0.12, 0.27, 0.32]) {
        const state = motion.create(false, g);
        run(state, true, 120, time);
        run(state, false, 120, 3);
        assert.ok(motion.atRest(state, false, g), `reversed at ${time}`);
        assert.ok(state.snaps <= 1);
    }
});

test('the motion does not depend on the frame rate', () => {
    for (const time of [0.1, 0.25, 0.5, 1]) {
        const a = run(motion.create(false, g), true, 60, time);
        const b = run(motion.create(false, g), true, 240, time);
        assert.ok(Math.abs(a.folder - b.folder) < 1, `folder at ${time}: ${a.folder} vs ${b.folder}`);
        const wa = motion.shapes(a, g).waist, wb = motion.shapes(b, g).waist;
        assert.ok(Math.abs(wa - wb) < 0.5, `waist at ${time}: ${wa} vs ${wb}`);
    }
});

test('shapes stay finite through a long stall and repeated toggles', () => {
    const state = motion.create(false, g);
    for (let i = 0; i < 12; i++) {
        run(state, i % 2 === 0, 60, 0.07 * (i % 3 + 1), s => {
            const shape = motion.shapes(s, g);
            for (const r of [shape.folder, shape.field])
                for (const v of [r.x, r.y, r.width, r.height]) assert.ok(Number.isFinite(v));
            const b = shape.bridge;
            for (const v of [b.x1, b.x2, b.x, b.height, b.radius, shape.melt, shape.meltRadius]) assert.ok(Number.isFinite(v));
            assert.ok(b.radius >= 0 && b.height >= 0 && shape.melt >= 0 && shape.melt <= 1 && shape.meltRadius >= 0);
            assert.ok(shape.folder.width > 30 && shape.folder.height > 30 && shape.field.width > 90);
        });
    }
    motion.step(state, 0.05, true, g); // the frame clock clamps stalls to 50 ms
    assert.ok(Number.isFinite(state.folder));
});

test('opening thins the drawn waist visibly, then through a hair only briefly, to the break', () => {
    const state = motion.create(false, g);
    let previous = drawnWaist(motion.shapes(state, g)), breakAt = null, hair = 0, worstStep = 0;
    let firstParted = null, meltAfter = 0;
    const trace = [];
    run(state, true, 240, 1, (s, t) => {
        const shape = motion.shapes(s, g);
        const waist = drawnWaist(shape);
        if (breakAt === null) {
            worstStep = Math.max(worstStep, Math.abs(waist - previous));
            if (waist > 0 && waist < 1) hair += 1 / 240;
            if (waist < 0) { breakAt = t; firstParted = waist; } else trace.push([t, waist]);
        } else if (t < breakAt + 0.03) {
            meltAfter = Math.max(meltAfter, shape.melt);
        }
        previous = waist;
    });
    assert.ok(breakAt !== null);
    // Continuous: no step of the waist jumps (8 px/step is the capsules' own pace).
    assert.ok(worstStep < 3, `waist step ${worstStep}`);
    assert.ok(firstParted > -2, `first parted waist ${firstParted}`);
    // Like a liquid thread, over the last 60 ms the waist is about
    // 36 px * sqrt(time left), so it thins visibly and then through a hair only
    // briefly: hair-thin (under 2 px thick) for one 240 Hz step or so.
    for (const [t, waist] of trace) {
        const left = breakAt - t;
        if (left > 0.06 || left < 0.01) continue;
        const law = 36 * Math.sqrt(left);
        assert.ok(waist > 0.75 * law && waist < 1.3 * law, `waist ${waist} with ${left} s left`);
    }
    assert.ok(hair <= 1 / 120 + 1e-9, `hair-thin for ${hair} s`);
    // Parted, the caps are soon shaped by the field blend alone.
    assert.equal(meltAfter, 1);
});

test('closing, the caps touch and the drawn bridge grows without a jump', () => {
    const state = motion.create(true, g);
    let previous = drawnWaist(motion.shapes(state, g)), joinedAt = null, worstStep = 0;
    run(state, false, 240, 1, (s, t) => {
        const waist = drawnWaist(motion.shapes(s, g));
        if (previous < 20) worstStep = Math.max(worstStep, Math.abs(waist - previous));
        if (joinedAt === null && previous < 0 && waist >= 0) joinedAt = t;
        previous = waist;
    });
    assert.ok(joinedAt !== null && joinedAt < 0.1, `joined at ${joinedAt}`);
    assert.ok(worstStep < 3, `waist step ${worstStep}`);
});

test('overlapping capsules always meet in a rounded concave junction', () => {
    // No frame of either direction shows the caps' circles crossing in a V.
    for (const open of [true, false]) {
        const state = motion.create(!open, g);
        let smallest = Infinity;
        run(state, open, 240, 1, s => {
            const shape = motion.shapes(s, g);
            const { gap, span } = capGap(shape);
            if (gap < -0.5 && span > 4) smallest = Math.min(smallest, shape.bridge.radius);
        });
        assert.ok(smallest > 8, `${open ? 'opening' : 'closing'} fillet radius ${smallest}`);
    }
});

test('the bridge never lifts the outline above the capsules', () => {
    // The arcs never can; the field blend is clipped to the pill's lines.
    for (const open of [true, false]) {
        const state = motion.create(!open, g);
        let worst = -Infinity;
        run(state, open, 240, 1.2, s => { worst = Math.max(worst, rise(motion.shapes(s, g))); });
        assert.ok(worst < 0.05, `${open ? 'opening' : 'closing'} lifts the outline ${worst} px`);
    }
});

test('the bridge meets each cap tangentially and its waist is where the shapes say', () => {
    const state = motion.create(false, g);
    let checked = 0, drawn = 0;
    run(state, true, 240, 0.4, s => {
        const shape = motion.shapes(s, g);
        const b = shape.bridge;
        if (!(b.radius > 0) || b.radius > 1000) return;
        const r1 = Math.min(shape.folder.width, shape.folder.height) / 2, r2 = Math.min(shape.field.width, shape.field.height) / 2;
        // The fillet circle touches both cap circles from outside.
        assert.ok(Math.abs(Math.hypot(b.x - b.x1, b.height) - (r1 + b.radius)) < 1e-6);
        assert.ok(Math.abs(Math.hypot(b.x2 - b.x, b.height) - (r2 + b.radius)) < 1e-6);
        checked++;
        // The drawn bridge's edge above its centre sits at the waist (while
        // melting the blend is solved for the same waist at the gap's middle).
        if (shape.melt > 0) return;
        const above = shape.neckY - shape.waist;
        assert.ok(outlineDistance(shape, b.x, above - 0.05) > 0 && outlineDistance(shape, b.x, above + 0.05) < 0);
        drawn++;
    });
    assert.ok(checked > 40 && drawn > 8, `${checked} bridges, ${drawn} unmelted`);
});

// How far the folder's facing side reaches past its cap along the centre line.
function tipReach(shape) {
    const b = shape.bridge, cy = shape.neckY, r1 = Math.min(shape.folder.width, shape.folder.height) / 2;
    let lo = b.x1, hi = (b.x1 + r1 + b.x2 - Math.min(shape.field.width, shape.field.height) / 2) / 2;
    for (let i = 0; i < 40; i++) {
        const m = (lo + hi) / 2;
        if (outlineDistance(shape, m, cy) <= 0) lo = m; else hi = m;
    }
    return lo - (b.x1 + r1);
}

// The folder's facing side, from its tip up to near its top, bulges outwards
// everywhere: no concave horn anywhere along it.
function convexFacing(shape) {
    const b = shape.bridge, cy = shape.neckY, r1 = Math.min(shape.folder.width, shape.folder.height) / 2;
    const edge = y => {
        let lo = b.x1, hi = b.x1 + r1 + tipReach(shape) + 1;
        for (let i = 0; i < 40; i++) {
            const m = (lo + hi) / 2;
            if (outlineDistance(shape, m, y) <= 0) lo = m; else hi = m;
        }
        return lo;
    };
    const xs = [];
    for (let j = 0; j <= 16; j++) xs.push(edge(cy - j));
    for (let j = 1; j < 16; j++) if (xs[j - 1] + xs[j + 1] - 2 * xs[j] > 0.02) return false;
    return true;
}

test('parted, the facing sides are convex lemons whose points blunt as they recede', () => {
    // As a goo filter draws metaballs: pointed just after the break (or just
    // before the touch), never concave, and receding on a smooth ease-out.
    for (const open of [true, false]) {
        const state = motion.create(!open, g);
        const tips = [];
        run(state, open, 240, 1, (s, t) => {
            const shape = motion.shapes(s, g);
            if (!(shape.waist < 0 && shape.melt > 0)) return;
            assert.ok(convexFacing(shape), `${open ? 'opening' : 'closing'} concave at ${t}`);
            tips.push({ t, reach: tipReach(shape), radius: tipRadius(shape) });
        });
        if (!open) tips.reverse();
        // Opening order (closing reversed): reach falls, radius grows while
        // the swelling is visible (a quarter pixel; nearly touching tips have
        // no measurable radius).
        for (let i = 1; i < tips.length; i++) {
            assert.ok(tips[i].reach <= tips[i - 1].reach + 1e-6, `reach rises at ${tips[i].t}`);
            assert.ok(tips[i - 1].reach - tips[i].reach < 1, `reach steps ${tips[i - 1].reach - tips[i].reach} at ${tips[i].t}`);
            if (tips[i].reach > 0.25 && Number.isFinite(tips[i - 1].radius))
                assert.ok(tips[i].radius >= tips[i - 1].radius - 0.05, `point sharpens at ${tips[i].t}`);
        }
        if (open) {
            // Visibly pointed at first (its tip well under the cap's 22 px
            // radius), blunt and gone over a couple of hundred milliseconds.
            assert.ok(tips[1].radius < 8, `first tip radius ${tips[1].radius}`);
            const span = tips[tips.length - 1].t - tips[0].t;
            assert.ok(span > 0.15 && span < 0.3, `swellings last ${span} s`);
            const at = time => tips.find(tip => tip.t - tips[0].t >= time);
            assert.ok(at(0.05).reach > 0.3 * tips[0].reach, `reach at 50 ms ${at(0.05).reach}`);
            assert.ok(at(0.15).reach < 0.1 * tips[0].reach, `reach at 150 ms ${at(0.15).reach}`);
        }
    }
});
