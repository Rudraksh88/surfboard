const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const vm = require('node:vm');
const load = path => {
    const context = vm.createContext({});
    vm.runInContext(readFileSync(`${__dirname}/ui/${path}`, 'utf8'), context);
    return context;
};
const layout = load('FanLayout.js');
const text = load('surfaces/BackdropText.js');

// The dock tooltip's thresholds (src/bin/surfboard_tooltip/backdrop.rs).
test('label text goes dark over light with the tooltip gap', () => {
    assert.equal(text.DARK_FROM, 0.62);
    assert.equal(text.LIGHT_BELOW, 0.50);
    assert.equal(text.nextDark(false, 0.3), false);
    assert.equal(text.nextDark(false, 0.619), false);
    assert.equal(text.nextDark(false, 0.62), true);
    assert.equal(text.nextDark(true, 0.5), true);
    assert.equal(text.nextDark(false, 0.5), false);
    assert.equal(text.nextDark(true, 0.499), false);
    assert.equal(text.nextDark(true, Number.NaN), true);
    assert.equal(text.nextDark(true, -1), true);
    assert.equal(text.nextDark(false, undefined), false);
});

test('the pill fill darkens the backdrop under its text', () => {
    assert.ok(Math.abs(text.underText(1, {r: 0, g: 0, b: 0, a: 0.3}) - 0.7) < 1e-12);
    assert.equal(text.underText(0.5, {r: 1, g: 1, b: 1, a: 0}), 0.5);
    assert.ok(Math.abs(text.underText(0, {r: 1, g: 1, b: 1, a: 1}) - 1) < 1e-12);
    assert.equal(text.underText(-1, {r: 0, g: 0, b: 0, a: 0.5}), -1);
    // The rig's default fill, #323232 at 0.32: dark from a backdrop of ~0.82.
    const fill = {r: 0x32 / 255, g: 0x32 / 255, b: 0x32 / 255, a: 0.32};
    assert.equal(text.nextDark(false, text.underText(0.81, fill)), false);
    assert.equal(text.nextDark(false, text.underText(0.83, fill)), true);
});

const BENDS = [0, 75, 100, 150];

test('probe points run along each resting label, inside the window', () => {
    for (const bend of BENDS) for (const count of [1, 2, 9, 13]) {
        const width = layout.windowWidth(bend);
        const height = layout.heightForSlots(count, bend);
        const originX = layout.originX(width, bend);
        const most = Math.floor(layout.probePoints / count);
        for (let index = 0; index < count; index++) {
            for (const labelWidth of [40, 120, layout.maximumLabelWidth(width, bend)]) {
                const [from, to] = layout.labelRun(labelWidth, 15);
                assert.ok(from < to && to === -32 - layout.labelGap - 15);
                assert.ok(Math.abs(to - from - (labelWidth - 30)) < 1e-9);
                const points = layout.rowSamples(index, count, bend, originX, height, from, to, most);
                assert.ok(points.length >= 2 && points.length <= most);
                // At most probeSpacing apart, evenly.
                const gap = Math.hypot(points[1][0] - points[0][0], points[1][1] - points[0][1]);
                assert.ok(gap <= layout.probeSpacing + 1e-9, `gap ${gap}`);
                // The row's centre line: each point `along` from the icon's
                // centre on the row's axis.
                const theta = layout.angle(index, count, bend) * Math.PI / 180;
                const cx = originX + layout.offset(index, count, bend);
                const cy = height - layout.bottomPadding - 32 - index * layout.step;
                const first = points[0], last = points[points.length - 1];
                assert.ok(Math.abs(first[0] - (cx + from * Math.cos(theta))) < 1e-9);
                assert.ok(Math.abs(first[1] - (cy + from * Math.sin(theta))) < 1e-9);
                assert.ok(Math.abs(last[0] - (cx + to * Math.cos(theta))) < 1e-9);
                assert.ok(Math.abs(last[1] - (cy + to * Math.sin(theta))) < 1e-9);
                for (const [x, y] of points) {
                    assert.ok(x >= 0 && x <= width && y >= 0 && y <= height, `${x},${y} off the window`);
                }
                // Upper rows tilt their labels up towards the left.
                if (theta > 0) assert.ok(first[1] < last[1]);
            }
        }
    }
});

test('probe points stay within their budget', () => {
    assert.equal(layout.rowSamples(0, 1, 75, 300, 140, -100, -50, 1).length, 1);
    assert.equal(layout.rowSamples(0, 1, 75, 300, 140, -100, -50, 0).length, 1);
    assert.equal(layout.rowSamples(0, 1, 75, 300, 140, -60, -60, 9).length, 1);
    assert.equal(layout.rowSamples(0, 1, 75, 300, 140, -300, 0, 9).length, 9);
    assert.equal(layout.rowSamples(0, 1, 75, 300, 140, -32, 0, 9).length, 3);
    const line = layout.lineSamples(10, 42, 7, 9);
    assert.deepEqual(JSON.parse(JSON.stringify(line)), [[10, 7], [26, 7], [42, 7]]);
    // A label narrower than its padding still gets a run.
    const [from, to] = layout.labelRun(10, 15);
    assert.ok(from <= to);
});

test('a label averages the points under its own text', () => {
    const room = 250, padding = 15;
    const [from, to] = layout.labelRun(room, padding);
    const most = 40;
    const positions = layout.runAlong(from, to, most);
    for (const width of [20, 31, 60, 120, 249, 250, 400]) {
        const [skip, count] = layout.labelPoints(width, room, padding, positions.length);
        assert.ok(count >= 1 && skip + count === positions.length);
        const [own] = layout.labelRun(Math.min(width, room), padding);
        // Every chosen point lies under the label's text; the one before it does not.
        for (let k = skip; k < positions.length; k++) assert.ok(positions[k] >= own - 1e-6 || count === 1);
        if (skip > 0) assert.ok(positions[skip - 1] < own);
    }
    assert.deepEqual(Array.from(layout.labelPoints(room, room, padding, positions.length)), [0, positions.length]);
});
