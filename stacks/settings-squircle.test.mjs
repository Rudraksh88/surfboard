import assert from 'node:assert/strict';
import test from 'node:test';
import { CIRCLE_K, cornerSpans, squirclePath } from './ui/settings/lib/squircle.mjs';

const all = (r) => ({ tl: r, tr: r, br: r, bl: r });

test('the path is the plate\'s: straight edges and one cubic per rounded corner', () => {
  const path = squirclePath(100, 60, all(22), 0.8);
  assert.equal((path.match(/C /g) || []).length, 4);
  assert.match(path, /^M 22 0 L 78 0 C 95.6 0 100 4.4 100 22 /);
  assert.ok(path.endsWith('Z'));
  // square corners are straight lines only
  const halves = squirclePath(100, 60, { tl: 22, bl: 22 }, 0.8);
  assert.equal((halves.match(/C /g) || []).length, 2);
  assert.match(halves, /^M 22 0 L 100 0 L 100 60 L 22 60 /);
});

test('an inset path shrinks the box and the radius alike', () => {
  const path = squirclePath(100, 60, all(22), 0.8, 1);
  assert.match(path, /^M 22 1 L 78 1 C 94.8 1 99 5.2 99 22 /);
});

test('radii clamp to half the box', () => {
  assert.match(squirclePath(30, 20, all(22), 0.8), /^M 10 0 L 20 0 C /);
});

test('circle k scans to the circle, within a pixel', () => {
  const r = 22;
  const spans = cornerSpans(r, CIRCLE_K);
  const rows = [];
  for (const s of spans) for (let y = s.y; y < s.y + s.height; y++) rows.push([y, s.x]);
  assert.equal(rows.length, r);
  for (const [y, x] of rows) {
    const dy = r - (y + 0.5);
    const circle = r - Math.sqrt(r * r - dy * dy);
    // the cubic is the circle to 0.03 % of r, steep rows magnify that
    assert.ok(Math.abs(x - circle) <= 1, `row ${y}: ${x} vs ${circle}`);
  }
});

test('the squircle fills more of its corner than the circle does', () => {
  const row = (spans, y) => spans.find((s) => y >= s.y && y < s.y + s.height).x;
  const circle = cornerSpans(22, CIRCLE_K);
  const squircle = cornerSpans(22, 0.8);
  for (let y = 0; y < 22; y++) assert.ok(row(squircle, y) <= row(circle, y), `row ${y}`);
  assert.ok(row(squircle, 6) < row(circle, 6));
});

test('rows that start alike merge, and spans run to the radius', () => {
  const spans = cornerSpans(22, 0.8);
  for (let i = 1; i < spans.length; i++) assert.notEqual(spans[i].x, spans[i - 1].x);
  for (const s of spans) assert.equal(s.x + s.width, 22);
  assert.deepEqual(cornerSpans(0, 0.8), []);
});
