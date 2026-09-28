const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const vm = require('node:vm');
const layout = vm.createContext({});
vm.runInContext(readFileSync(`${__dirname}/ui/FanLayout.js`, 'utf8'), layout);

test('capacity reserves overflow and fits the available height', () => {
    for (const available of [300, 510, 786, 1086, 1986]) {
        for (const requested of [1, 8, 20, 50, 100]) {
            for (const bend of [0, 75, 150]) {
                const limit = layout.itemLimit(available, requested, bend);
                assert.ok(limit >= 1 && limit <= Math.min(requested, 50));
                assert.ok(layout.heightForSlots(limit + 1, bend) <= available);
            }
        }
    }
});

// Settings → Stacks → Fan curve: the slider's whole range.
const BENDS = [0, 25, 50, 75, 100, 125, 150];

test('full filename and icon corners stay within the Fan throughout motion, at every curve', () => {
    for (const bend of BENDS) for (const width of [304, 360, 420, layout.windowWidth(bend)]) {
        for (const count of [1, 2, 9, 13, 24]) {
            const height = layout.heightForSlots(count, bend);
            for (let frame = 0; frame <= 30; frame++) {
                const progress = frame / 30;
                for (let index = 0; index < count; index++) {
                    const pose = layout.pose(progress, index, count);
                    const angle = layout.angle(index, count, bend) * pose * Math.PI / 180;
                    const scale = 0.8 + 0.2 * pose;
                    const cx = layout.originX(width, bend) + layout.offset(index, count, bend) * pose;
                    const cy = height - layout.bottomPadding - 32 - index * layout.step * pose;
                    const labelLeft = -32 - layout.labelGap - layout.maximumLabelWidth(width, bend);
                    const boxes = [[-32, -32, 32, 32], [labelLeft, -16, -32 - layout.labelGap, 16]];
                    for (const [left, top, right, bottom] of boxes) {
                        for (const x of [left, right]) for (const y of [top, bottom]) {
                            const px = cx + scale * (x * Math.cos(angle) - y * Math.sin(angle));
                            const py = cy + scale * (x * Math.sin(angle) + y * Math.cos(angle));
                            assert.ok(px >= 2 && px <= width - 2 && py >= 2 && py <= height - 2,
                                `clipped at bend=${bend}, width=${width}, count=${count}, frame=${frame}, item=${index}: ${px},${py}`);
                        }
                    }
                }
            }
        }
    }
});

test('stagger is bounded and reversible, including larger limits', () => {
    for (const count of [1, 9, 51]) for (let index = 0; index < count; index++) {
        assert.equal(layout.pose(0, index, count), 0);
        assert.equal(layout.pose(1, index, count), 1);
        let previous = 0;
        for (let frame = 0; frame <= 100; frame++) {
            const current = layout.pose(frame / 100, index, count);
            assert.ok(Number.isFinite(current) && current >= previous && current <= 1);
            previous = current;
        }
    }
});

test('each resting row stands normal to the curve through the icon centres', () => {
    const h = 1e-4;
    for (const bend of BENDS) for (const count of [1, 2, 9, 12, 24, 51]) for (let index = 0; index < count; index++) {
        const dx = layout.offset(index + h, count, bend) - layout.offset(index - h, count, bend);
        const tangent = Math.atan2(dx, 2 * h * layout.step) * 180 / Math.PI;
        assert.ok(Math.abs(layout.angle(index, count, bend) - tangent) < 1e-6,
            `bend=${bend}, count=${count}, item=${index}: ${layout.angle(index, count, bend)} vs ${tangent}`);
    }
});

test('the default curve is the accepted one, and the window keeps its label room at every curve', () => {
    assert.equal(layout.windowWidth(), 431);
    assert.equal(layout.windowWidth(75), 431);
    assert.equal(layout.offset(8, 9), 75);
    assert.equal(layout.offset(8, 9, Number.NaN), 75);
    const room = layout.maximumLabelWidth(layout.windowWidth(75), 75);
    for (const bend of BENDS) {
        assert.equal(layout.maximumLabelWidth(layout.windowWidth(bend), bend), room);
        assert.equal(layout.offset(8, 9, bend), bend);
    }
    // The accepted curve keeps its window; stronger ones grow only its top.
    assert.equal(layout.heightForSlots(9), 64 + 64 + 12 + 8 * 78);
    assert.equal(layout.heightForSlots(9, 75), layout.heightForSlots(9));
    assert.equal(layout.topPaddingFor(0), 64);
    assert.ok(layout.topPaddingFor(150) > layout.topPaddingFor(100) && layout.topPaddingFor(100) > 64);
    // A straight column does not turn its rows.
    for (let index = 0; index < 9; index++) assert.equal(layout.angle(index, 9, 0), 0);
});

test('short folders keep the gentle bottom of the curve', () => {
    assert.equal(layout.offset(1, 2), layout.offset(1, 9));
    assert.equal(layout.angle(1, 2), layout.angle(1, 9));
    assert.equal(layout.offset(0, 1), 0);
    assert.equal(layout.angle(0, 1), 0);
});
