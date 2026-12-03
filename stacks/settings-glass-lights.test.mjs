import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { STOPS, activeLayers, mutedLayers, paddedStops } from './ui/settings/lib/glass-lights.mjs';

// The generator's own art (scripts/glassgen.py, baked, device radius 11.25:
// 15 px dots at 1.5), read back as layers.
const DEVICE_RADIUS = 11.25;
function svgLayers(name) {
  const svg = readFileSync(new URL(`./fixtures/glass/${name}.svg`, import.meta.url), 'utf8');
  const layers = [];
  const re = /<(linearGradient|radialGradient) ([^>]*)>(.*?)<\/\1>/g;
  let m;
  while ((m = re.exec(svg))) {
    const attr = (k) => Number(new RegExp(`\\b${k}="([^"]*)"`).exec(m[2])[1]);
    const stops = [...m[3].matchAll(/offset="([^"]*)" stop-color="rgb\((\d+),(\d+),(\d+)\)" stop-opacity="([^"]*)"/g)]
      .map((s) => ({ offset: Number(s[1]), color: [Number(s[2]), Number(s[3]), Number(s[4])], alpha: Number(s[5]) }));
    layers.push(m[1] === 'linearGradient' ? { kind: 'linear', y1: attr('y1'), y2: attr('y2'), stops }
                                           : { kind: 'radial', cx: attr('cx'), cy: attr('cy'), r: attr('r'), stops });
  }
  return layers;
}

function same(actual, expected, label) {
  assert.equal(actual.length, expected.length, `${label}: layer count`);
  actual.forEach((a, i) => {
    const e = expected[i];
    const at = `${label} layer ${i}`;
    assert.equal(a.kind, e.kind, at);
    for (const k of a.kind === 'linear' ? ['y1', 'y2'] : ['cx', 'cy', 'r']) assert.ok(Math.abs(a[k] - e[k]) < 1e-3, `${at} ${k}`);
    assert.equal(a.stops.length, e.stops.length, `${at} stops`);
    a.stops.forEach((s, j) => {
      assert.ok(Math.abs(s.offset - e.stops[j].offset) < 1e-3, `${at} stop ${j} offset`);
      assert.deepEqual(s.color, e.stops[j].color, `${at} stop ${j} colour`);
      assert.ok(Math.abs(s.alpha - e.stops[j].alpha) < 1e-3, `${at} stop ${j} alpha ${s.alpha} vs ${e.stops[j].alpha}`);
    });
  });
}

test('the three looks are the generator\'s art, every hue', () => {
  for (const hue of ['red', 'yellow', 'green']) {
    same(activeLayers(hue, 0, 0, DEVICE_RADIUS), svgLayers(`${hue}-idle`), `${hue} idle`);
    same(activeLayers(hue, 1, 0, DEVICE_RADIUS), svgLayers(`${hue}-hover`), `${hue} hover`);
    same(activeLayers(hue, 0, 1, DEVICE_RADIUS), svgLayers(`${hue}-pressed`), `${hue} pressed`);
    // pressed is pressed, hovered or not
    same(activeLayers(hue, 1, 1, DEVICE_RADIUS), svgLayers(`${hue}-pressed`), `${hue} pressed while hovered`);
  }
});

test('the inactive window\'s muted glass is the generator\'s too', () => {
  same(mutedLayers(0, 0, DEVICE_RADIUS), svgLayers('inactive-idle'), 'inactive idle');
  same(mutedLayers(1, 0, DEVICE_RADIUS), svgLayers('inactive-hover'), 'inactive hover');
  same(mutedLayers(0, 1, DEVICE_RADIUS), svgLayers('inactive-pressed'), 'inactive pressed');
});

test('hover eases the light in, without a step', () => {
  const base = (h) => activeLayers('red', h, 0, DEVICE_RADIUS)[0].stops[0].color[0] + activeLayers('red', h, 0, DEVICE_RADIUS)[0].stops[0].color[1];
  let last = base(0);
  for (let h = 0.05; h <= 1.0001; h += 0.05) {
    const v = base(h);
    assert.ok(v >= last && v - last <= 6, `at ${h.toFixed(2)}: ${last} -> ${v}`);
    last = v;
  }
});

test('a rim keeps a device pixel or more at any scale', () => {
  const rimInner = (dr) => {
    const rim = activeLayers('green', 0, 0, dr)[3];
    return rim.r * (1 - rim.stops[0].offset) / 7 * dr;
  };
  for (const dr of [7.5, 11.25, 15, 22.5]) assert.ok(rimInner(dr) >= 2.3 - 1e-9, `device radius ${dr}`);
});

test('stops pad to a fixed count with the last one', () => {
  const padded = paddedStops([{ offset: 0 }, { offset: 1 }]);
  assert.equal(padded.length, STOPS + 1);
  assert.equal(padded[STOPS].offset, 1);
});
