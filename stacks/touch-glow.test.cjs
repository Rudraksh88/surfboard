const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const vm = require('node:vm');
const glow = vm.createContext({});
vm.runInContext(readFileSync(`${__dirname}/native/TouchGlow.js`, 'utf8'), glow);

test('a press brings the light up under the pointer within ~100 ms, from what a fade left', () => {
    let last = glow.press(0, 0);
    assert.deepEqual({ ...last }, { light: 0, spread: 1 });
    for (let t = 0.005; t <= 0.2; t += 0.005) {
        const g = glow.press(t, 0);
        assert.ok(g.light >= last.light && g.light <= 1 && g.spread === 1);
        last = g;
    }
    assert.ok(glow.press(0.033, 0).light > 0.5 && glow.press(glow.pressTime, 0).light === 1);
    // From rest (a faded glow is spread out) and mid-fade alike, the light
    // starts at the pointer's radius, keeping what light is left.
    for (const t of [0.1, glow.releaseTime]) {
        const fading = glow.release(t, 1);
        assert.ok(fading.spread > 2);
        assert.deepEqual({ ...glow.press(0, fading.light) }, { light: fading.light, spread: 1 });
    }
    assert.deepEqual({ ...glow.press(1, 0.3) }, { light: 1, spread: 1 });
});

test('a hover\'s light fades where it is as the pointer leaves, as a release fades', () => {
    for (let t = 0; t < glow.releaseTime + 0.1; t += 0.01) {
        const left = glow.leave(t, 0.8);
        assert.equal(left.spread, 1);
        assert.equal(left.light, glow.release(t, 0.8).light);
    }
});

test('let go, the light spreads out and fades as the reference does', () => {
    // iOS 26 (Apple Music's menu), from release at 30 fps: the peak's share
    // of the held light, and the half-width's growth.
    const peak = [[0.033, 0.93], [0.067, 0.82], [0.1, 0.66], [0.133, 0.5], [0.167, 0.41],
                  [0.2, 0.31], [0.233, 0.24], [0.3, 0.11], [0.367, 0.08], [0.433, 0.04]];
    for (const [t, want] of peak) {
        const got = glow.release(t, 1).light;
        assert.ok(Math.abs(got - want) < 0.04, `light ${got} at ${t} s, want ${want}`);
    }
    const width = [[0.067, 2.0], [0.1, 2.25], [0.133, 2.5]];
    for (const [t, want] of width) {
        const got = glow.release(t, 1).spread;
        assert.ok(Math.abs(got - want) < 0.25, `spread ${got} at ${t} s, want ${want}`);
    }
    // Monotonic, smooth to the end, and dark after it.
    let last = glow.release(0, 1);
    assert.deepEqual({ ...last }, { light: 1, spread: 1 });
    for (let t = 0.004; t < glow.releaseTime + 0.1; t += 0.004) {
        const g = glow.release(t, 1);
        assert.ok(g.light <= last.light && g.spread >= last.spread);
        assert.ok(last.light - g.light < 0.03, `light drops ${last.light - g.light} at ${t} s`);
        last = g;
    }
    assert.equal(last.light, 0);
    assert.ok(glow.release(glow.releaseTime - 1e-6, 1).light < 0.01);
    // A quick click lets go before the light is full: it fades from there.
    const quick = glow.press(0.04, 0);
    assert.deepEqual({ ...glow.release(0, quick.light) }, { light: quick.light, spread: 1 });
});
