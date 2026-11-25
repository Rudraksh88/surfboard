import { test } from 'node:test';
import assert from 'node:assert/strict';
import { magnifiedRow, smoothShapes, entryShift, samePoses } from './ui/dock/lib/zoom-row.mjs';

const close = (a, b, eps = 1e-9) => Math.abs(a - b) < eps;

test('the magnified row packs the scaled widths about the centre', () => {
    const row = magnifiedRow([66, 22, 66], [1.5, 1, 1.2], 10);
    assert.ok(close(row.rest, 66 + 22 + 66 + 20));
    assert.ok(close(row.total, 99 + 22 + 79.2 + 20));
    assert.ok(close(row.restCentres[0], -row.rest / 2 + 33));
    assert.ok(close(row.centres[0], -row.total / 2 + 49.5));
    row.shifts.forEach((s, i) => assert.ok(close(s, row.centres[i] - row.restCentres[i])));
    // At rest scale the shifts are nothing.
    magnifiedRow([66, 22, 66], [1, 1, 1], 10).shifts.forEach(s => assert.ok(close(s, 0)));
});

test('a tile entering or leaving at scale 1 leaves the other tiles\' shifts as they were', () => {
    const widths = [66, 66, 22, 66, 66], scales = [1.1, 1.6, 1, 1.4, 1.05];
    const before = magnifiedRow(widths, scales, 10).shifts;
    for (const at of [0, 2, 5]) {
        const w = widths.slice(), s = scales.slice();
        w.splice(at, 0, 66);
        s.splice(at, 0, 1);
        const after = magnifiedRow(w, s, 10).shifts;
        const kept = after.filter((_, i) => i !== at);
        kept.forEach((shift, i) => assert.ok(close(shift, before[i]), `insert at ${at}, tile ${i}: ${shift} vs ${before[i]}`));
        // And the newcomer is where entryShift puts it from either neighbour.
        const left = at > 0 ? { shift: before[at - 1], width: widths[at - 1], scale: scales[at - 1] } : null;
        const right = at < widths.length ? { shift: before[at], width: widths[at], scale: scales[at] } : null;
        assert.ok(close(entryShift(left, right), after[at]), `insert at ${at}: ${entryShift(left, right)} vs ${after[at]}`);
        if (left && right) assert.ok(close(entryShift(null, right), after[at]));
    }
    assert.equal(entryShift(null, null), 0);
});

test('shapes smooth by tile key: a new tile grows in from 0, the others carry on', () => {
    // A new hover starts on its targets.
    const first = smoothShapes(null, ['a', 'b'], [0.2, 0.9], 0.5);
    assert.deepEqual(first.shapes, [0.2, 0.9]);
    assert.equal(first.moving, false);
    // Mid-hover a tile enters before b: a and b keep moving from where they
    // were, the newcomer starts at 0.
    const next = smoothShapes(first.byKey, ['a', 'new', 'b'], [0.4, 1, 0.5], 0.5);
    assert.ok(close(next.shapes[0], 0.3) && close(next.shapes[1], 0.5) && close(next.shapes[2], 0.7));
    assert.equal(next.moving, true);
    // A tile that left is dropped.
    const after = smoothShapes(next.byKey, ['a', 'b'], [0.4, 0.5], 0.5);
    assert.deepEqual(Object.keys(after.byKey), ['a', 'b']);
    // Within epsilon a shape lands on its target.
    const land = smoothShapes({ a: 0.4995 }, ['a'], [0.5], 0.5);
    assert.equal(land.shapes[0], 0.5);
    assert.equal(land.moving, false);
    // alpha 1: straight to the targets.
    assert.deepEqual(smoothShapes({ a: 0 }, ['a', 'b'], [0.3, 0.6], 1).shapes, [0.3, 0.6]);
});

test('poses match by key within epsilon, and differ on any key, scale or shift change', () => {
    const pose = { a: { scale: 1.5, shift: -12 }, b: { scale: 1, shift: 0 } };
    assert.ok(samePoses(pose, { b: { scale: 1, shift: 0 }, a: { scale: 1.5 + 1e-6, shift: -12 } }));
    assert.ok(!samePoses(pose, { a: { scale: 1.5, shift: -12 } }));
    assert.ok(!samePoses(pose, { a: { scale: 1.5, shift: -12 }, c: { scale: 1, shift: 0 } }));
    assert.ok(!samePoses(pose, { a: { scale: 1.51, shift: -12 }, b: { scale: 1, shift: 0 } }));
    assert.ok(!samePoses(pose, { a: { scale: 1.5, shift: -11.9 }, b: { scale: 1, shift: 0 } }));
    assert.ok(!samePoses(null, pose));
    assert.ok(samePoses({}, {}));
});
