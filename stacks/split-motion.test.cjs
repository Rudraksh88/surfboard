const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const vm = require('node:vm');
const motion = vm.createContext({});
vm.runInContext(readFileSync(`${__dirname}/ui/SplitMotion.js`, 'utf8'), motion);

// The Grid header's actions: 44 px folder, 8 px gap, 260 px field, 100 px pill.
const g = { width: 312, pill: 100, size: 44, field: 260 };
// The same with the pill's continuous caps (GridStyle.pillCornerExponent,
// pillCapReach, pillCapJunctionExponent).
const gc = { ...g, exponent: 2.05, reach: 1.18, junction: 2.25 };

// Step at `hz` for `seconds`, calling `visit(state, time)` after each frame.
function run(state, open, hz, seconds, visit, geo = g) {
    const frames = Math.round(hz * seconds);
    for (let i = 1; i <= frames; i++) {
        motion.step(state, 1 / hz, open, geo);
        if (visit) visit(state, i / hz);
    }
    return state;
}

// The outline, from a JS copy of glassblob.frag's distance field (p-norm or
// continuous capsules, the fillet-arc bridge, melting into the field blend).
const defaultExponent = -1 / Math.log2(0.5 + 0.375 * 0.6073);
function capsuleDistance(px, py, r, geo = g, facing = 0, circle = 0) {
    let exponent = geo.exponent || defaultExponent, reach = geo.reach || 1, end = geo.junction || exponent;
    const hx = r.width / 2, hy = r.height / 2, rad = Math.min(hx, hy);
    if (facing && circle > 0 && (px - r.x - hx) * facing > 0) {
        exponent += (2 - exponent) * circle; end += (2 - end) * circle; reach += (1 - reach) * circle;
    }
    const cx = Math.abs(px - r.x - hx), cy = Math.abs(py - r.y - hy);
    if (reach <= 1 && end === exponent) {
        const qx = cx - hx + rad, qy = cy - hy + rad;
        const ox = Math.max(qx, 0), oy = Math.max(qy, 0);
        const corner = ox === 0 && oy === 0 ? 0 : Math.pow(Math.pow(ox, exponent) + Math.pow(oy, exponent), 1 / exponent);
        return corner + Math.min(Math.max(qx, qy), 0) - rad;
    }
    const wide = hx >= hy;
    const [lx, ly, ax, ay] = wide ? [hx, hy, cx, cy] : [hy, hx, cy, cx];
    const bx = Math.min(rad * reach, lx), by = rad;
    const stretch = reach > 1 ? Math.max(0, Math.min(1, (bx / rad - 1) / (reach - 1))) : 0;
    const qx = ax - lx + bx, qy = ay - ly + by;
    if (qx <= 0 && qy <= 0) return Math.max(qx - bx, qy - by);
    const ux = Math.max(qx, 0) / bx, uy = Math.max(qy, 0) / by;
    const t = Math.atan2(uy, ux) * 2 / Math.PI;
    const n = exponent + (exponent + (end - exponent) * stretch - exponent) * t * t * (3 - 2 * t);
    const f = Math.pow(Math.pow(ux, n) + Math.pow(uy, n), 1 / n);
    const k = Math.pow(f, 1 - n);
    return (f - 1) / Math.max(Math.hypot(k * Math.pow(ux, n - 1) / bx, k * Math.pow(uy, n - 1) / by), 1e-6);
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
function outlineDistance(shape, px, py, geo = g) {
    const w = shape.facingCircle || 0;
    const b = capsuleDistance(px, py, shape.field, geo, -1, w);
    const a = capsuleDistance(px, py, shape.folder, geo, 1, w);
    let d = Math.min(a, b, bridgeDistance(shape.bridge, shape.neckY, px, py));
    if (shape.melt > 0) {
        let field = shape.meltRadius > 0 ? smoothUnion(a, b, shape.meltRadius) : Math.min(a, b);
        field = Math.max(field, Math.abs(py - shape.neckY) - Math.max(shape.folder.height, shape.field.height) / 2);
        d += (field - d) * shape.melt;
    }
    const m = shape.pillMerge || 0;
    if (m > 0) {
        const left = Math.min(shape.folder.x, shape.field.x);
        const pill = { x: left, y: shape.field.y, width: shape.field.x + shape.field.width - left, height: shape.field.height };
        const joined = capsuleDistance(px, py, pill, geo);
        const merged = Math.min(joined, b, Math.max(a, joined - shape.folderSlack));
        d += (merged - d) * m;
    }
    return d;
}
// How far the outline rises above the capsules' top line between their
// facing cap centres (sphere-traced down each column).
function rise(shape, geo = g) {
    const x0 = shape.folder.x + shape.folder.width / 2, x1 = shape.field.x + shape.field.height / 2;
    const top = Math.min(shape.folder.y, shape.field.y);
    let worst = -Infinity;
    for (let x = Math.min(x0, x1); x <= Math.max(x0, x1); x += 0.5) {
        let y = top - 6;
        for (let i = 0; i < 200 && y < 22; i++) {
            const d = outlineDistance(shape, x, y, geo);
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

test('continuous caps: the shader copy and SplitMotion agree', () => {
    const rects = [{ x: 212, y: 0, width: 100, height: 44 }, { x: 0, y: 0, width: 44, height: 44 },
                   { x: 52, y: 0, width: 260, height: 44 }, { x: 3, y: 2, width: 50, height: 38 }];
    for (const geo of [g, gc]) {
        for (const r of rects) {
            for (let i = 0; i < 400; i++) {
                const px = r.x - 6 + ((i * 37) % 101) / 100 * (r.width + 12);
                const py = r.y - 6 + ((i * 53) % 97) / 96 * (r.height + 12);
                for (const [facing, circle] of [[0, 0], [1, 0.4], [-1, 1]]) {
                    const a = capsuleDistance(px, py, r, geo, facing, circle);
                    const b = motion.capsuleDistance(px, py, r, geo, facing, circle);
                    assert.ok(Math.abs(a - b) < 1e-9, `${px},${py}: ${a} vs ${b}`);
                }
            }
        }
    }
});

test('continuous caps: round tips, easing into the long sides past the radius; a round capsule stays round', () => {
    const r = { x: 0, y: 0, width: 147, height: 72 }, R = 36;
    // The top edge's depth below the top line, in radii, s radii from the end.
    const depth = s => {
        let lo = 0, hi = R;
        for (let i = 0; i < 50; i++) {
            const m = (lo + hi) / 2;
            if (capsuleDistance(s * R, m, r, gc) > 0) lo = m; else hi = m;
        }
        return lo / R;
    };
    // Within 0.01 radii of macOS 26's Notes toolbar and tab pills: 0.421,
    // 0.219, 0.098, 0.036, 0.023, 0.010 and 0.005 at 0.2, 0.4, 0.6, 0.8, 0.9,
    // 1.0 and 1.1 radii; a circle has 0.4, 0.2, 0.083, 0.020, 0.005 and
    // nothing from 1.
    const expected = [[0.2, 0.421], [0.4, 0.219], [0.6, 0.098], [0.8, 0.036], [0.9, 0.023], [1.0, 0.010],
                      [1.1, 0.005]];
    for (const [s, d] of expected) assert.ok(Math.abs(depth(s) - d) < 0.01, `depth at ${s}: ${depth(s)}`);
    assert.ok(depth(1.0) > 0.004 && depth(1.5) < 1e-6);
    // The tip is round, not pointed: its first 0.1 radii up from the end
    // follow a circle within 0.001 radii.
    const tip = v => {
        let lo = 0, hi = R;
        for (let i = 0; i < 50; i++) {
            const m = (lo + hi) / 2;
            if (capsuleDistance(m, R - v * R, r, gc) > 0) lo = m; else hi = m;
        }
        return lo / R;
    };
    for (const v of [0.05, 0.1]) assert.ok(Math.abs(tip(v) - (1 - Math.sqrt(1 - v * v))) < 0.001, `tip at ${v}: ${tip(v)}`);
    // The 44 px folder button keeps plain corners of exponent 2.05, a quarter
    // of a px or less from a circle all round (stretched, it would be more).
    const button = { x: 0, y: 0, width: 44, height: 44 };
    for (let a = 0; a < Math.PI * 2; a += 0.05) {
        const d = capsuleDistance(22 + 22 * Math.cos(a), 22 + 22 * Math.sin(a), button, gc);
        assert.ok(Math.abs(d) < 0.25, `button at ${a.toFixed(2)}: ${d}`);
    }
});

test('continuous caps: merged, the pair is the pill, at rest exactly', () => {
    const closed = motion.shapes(motion.create(false, gc), gc);
    let worst = -Infinity;
    for (let x = closed.field.x - 2; x <= closed.field.x + 50; x += 0.25) {
        for (let y = -2; y <= 46; y += 0.25) {
            const b = capsuleDistance(x, y, closed.field, gc);
            if (Math.abs(b) < 1) worst = Math.max(worst, Math.abs(outlineDistance(closed, x, y, gc) - b));
        }
    }
    assert.ok(worst < 1e-9, `the resting outline is ${worst} px off the pill`);
    assert.deepEqual([closed.pillMerge, closed.folderSlack], [1, 0]);
    // Apart, two capsules.
    const open = motion.shapes(motion.create(true, gc), gc);
    assert.deepEqual([open.folder.x, open.folder.width, open.field.x, open.field.width, open.pillMerge],
                     [0, 44, 52, 260, 0]);
    assert.equal(motion.shapes(motion.create(false, g), g).pillMerge, 0);
});

test('continuous caps: the split never lifts the outline and keeps a rounded junction', () => {
    for (const open of [true, false]) {
        const state = motion.create(!open, gc);
        let worst = -Infinity, smallest = Infinity;
        run(state, open, 240, 1.2, s => {
            const shape = motion.shapes(s, gc);
            worst = Math.max(worst, rise(shape, gc));
            const { gap, span } = capGap(shape);
            if (gap < -0.5 && span > 4) smallest = Math.min(smallest, shape.bridge.radius);
        }, gc);
        assert.ok(worst < 0.05, `${open ? 'opening' : 'closing'} lifts the outline ${worst} px`);
        assert.ok(smallest > 8, `${open ? 'opening' : 'closing'} fillet radius ${smallest}`);
    }
});

test('the folder owns none of the per-capsule terms at home and all of them apart, without a jump', () => {
    for (const geo of [g, gc]) {
        assert.equal(motion.shapes(motion.create(false, geo), geo).folderShare, 0);
        assert.equal(motion.shapes(motion.create(true, geo), geo).folderShare, 1);
        for (const open of [true, false]) {
            const state = motion.create(!open, geo);
            let last = motion.shapes(state, geo).folderShare, worst = 0;
            run(state, open, 240, 1.2, s => {
                const share = motion.shapes(s, geo).folderShare;
                worst = Math.max(worst, Math.abs(share - last));
                last = share;
            }, geo);
            assert.ok(worst < 0.2, `${open ? 'opening' : 'closing'} share steps ${worst} in a frame`);
        }
    }
});

test('continuous caps: merged, the left cap is already the resting pill\'s (no tuck once home)', () => {
    const topAt = (shape, x) => {
        let lo = -4, hi = 22;
        if (outlineDistance(shape, x, 22, gc) > 0) return null;
        for (let i = 0; i < 50; i++) {
            const m = (lo + hi) / 2;
            if (outlineDistance(shape, x, m, gc) > 0) lo = m; else hi = m;
        }
        return hi;
    };
    const rest = motion.shapes(motion.create(false, gc), gc);
    const restCap = [2, 5, 10, 15, 20, 22, 24, 26].map(s => topAt(rest, rest.field.x + s));
    const state = motion.create(true, gc);
    let checked = 0, worst = 0;
    run(state, false, 240, 1.2, s => {
        const shape = motion.shapes(s, gc);
        if (shape.pillMerge < 1 || shape.folder.height > shape.field.height + 1e-6) return;
        const left = Math.min(shape.folder.x, shape.field.x);
        [2, 5, 10, 15, 20, 22, 24, 26].forEach((s, k) => {
            const y = topAt(shape, left + s);
            if (y !== null && restCap[k] !== null) worst = Math.max(worst, Math.abs(y - restCap[k]));
        });
        checked++;
    }, gc);
    assert.ok(checked > 20, `only ${checked} merged frames`);
    // The field's round facing end still shows through the pill's faint tail
    // by a hundredth of a px for a few px out.
    assert.ok(worst < 0.03, `the merged left cap is ${worst} px off the resting pill's`);
});

test('the folder\'s stretch eases in from rest instead of squashing it at once', () => {
    // At 144 Hz from the open rest the folder's spring gives it 294 px/s on
    // the first frame; a stretch read straight off the speed took 2.4 px off
    // its height then and 1.1 px the next.
    for (const geo of [g, gc]) {
        const state = motion.create(true, geo);
        let last = motion.shapes(state, geo).folder.height, first = null, worst = 0;
        run(state, false, 144, 1.5, s => {
            const height = motion.shapes(s, geo).folder.height;
            if (first === null) first = Math.abs(height - last);
            worst = Math.max(worst, Math.abs(height - last));
            last = height;
        }, geo);
        assert.ok(first < 0.5, `the first frame takes ${first} px off the folder`);
        assert.ok(worst < 1, `a frame changes the folder's height by ${worst} px`);
    }
});

test('closing, the bridge fills without surging and eases out flat', () => {
    // The neck: the deepest top edge between the folder's centre and the
    // field's cap centre. Its fill used to surge twice after the join (the
    // circles' crossing height, then a flattening over 20 px of overlap) and
    // stop within a few frames.
    for (const geo of [g, gc]) {
        const neck = shape => {
            const x1 = shape.folder.x + shape.folder.width / 2, x2 = shape.field.x + shape.field.height / 2;
            let deepest = 0;
            for (let x = Math.min(x1, x2); x <= Math.max(x1, x2); x += 0.25) {
                if (outlineDistance(shape, x, 22, geo) > 0) continue;
                let lo = -4, hi = 22;
                for (let i = 0; i < 40; i++) {
                    const m = (lo + hi) / 2;
                    if (outlineDistance(shape, x, m, geo) > 0) lo = m; else hi = m;
                }
                deepest = Math.max(deepest, hi);
            }
            return deepest;
        };
        const state = motion.create(true, geo);
        const depths = [];
        run(state, false, 144, 0.5, s => depths.push(neck(motion.shapes(s, geo))), geo);
        const start = depths.findIndex((d, i) => i > 2 && d < 20.5);
        // From the join's peak on: how far the fill rate climbs back above
        // its running minimum (a surge), and how hard it brakes after its
        // last crest.
        const rates = depths.slice(start + 1).map((d, i) => depths[start + i] - d).slice(0, 45);
        const join = rates.indexOf(Math.max(...rates.slice(0, 8)));
        const tail = rates.slice(join);
        let low = Infinity, rise = 0, brake = 0;
        tail.forEach((r, i) => {
            low = Math.min(low, r);
            rise = Math.max(rise, r - low);
            // Braking once the join's own quick start has died down.
            if (i && tail[i - 1] < 0.7) brake = Math.max(brake, tail[i - 1] - r);
        });
        assert.ok(rise < 0.15, `the fill surges by ${rise} px a frame`);
        assert.ok(brake < 0.08, `the fill brakes by ${brake} px a frame`);
    }
});
