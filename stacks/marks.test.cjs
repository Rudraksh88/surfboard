const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const vm = require('node:vm');
const marks = vm.createContext({});
vm.runInContext(readFileSync(`${__dirname}/ui/Marks.js`, 'utf8'), marks);

const order = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
const plain = { ctrl: false, shift: false };
const ctrl = { ctrl: true, shift: false };
const shift = { ctrl: false, shift: true };
const both = { ctrl: true, shift: true };
// Arrays made in the module's context compare by value.
const marked = s => [...s.marked];

test('a plain press marks only the item', () => {
    const s = marks.create();
    marks.press(s, order, 'c', plain);
    marks.press(s, order, 'e', plain);
    assert.deepEqual(marked(s), ['e']);
    assert.equal(s.cursor, 'e');
});

test('Ctrl+click toggles items in and out, in model order', () => {
    const s = marks.create();
    marks.press(s, order, 'e', plain);
    marks.press(s, order, 'b', ctrl);
    marks.press(s, order, 'g', ctrl);
    assert.deepEqual(marked(s), ['b', 'e', 'g']);
    marks.press(s, order, 'e', ctrl);
    assert.deepEqual(marked(s), ['b', 'g']);
    assert.equal(s.cursor, 'e');
});

test('Shift+click selects the range from the anchor and moves it on the next one', () => {
    const s = marks.create();
    marks.press(s, order, 'b', plain);
    marks.press(s, order, 'e', shift);
    assert.deepEqual(marked(s), ['b', 'c', 'd', 'e']);
    marks.press(s, order, 'c', shift);
    assert.deepEqual(marked(s), ['b', 'c']);
    marks.press(s, order, 'a', shift);
    assert.deepEqual(marked(s), ['a', 'b']);
});

test('Shift+click keeps the items Ctrl picked before the range began', () => {
    const s = marks.create();
    marks.press(s, order, 'a', plain);
    marks.press(s, order, 'f', ctrl);
    marks.press(s, order, 'h', shift);
    assert.deepEqual(marked(s), ['a', 'f', 'g', 'h']);
    // Ctrl+Shift does the same.
    marks.press(s, order, 'g', both);
    assert.deepEqual(marked(s), ['a', 'f', 'g']);
});

test('a range from an item Ctrl unmarked includes it, as Dolphin', () => {
    const s = marks.create();
    marks.press(s, order, 'c', plain);
    marks.press(s, order, 'c', ctrl);
    assert.deepEqual(marked(s), []);
    marks.press(s, order, 'e', shift);
    assert.deepEqual(marked(s), ['c', 'd', 'e']);
});

test('Shift+click with nothing anchored marks just that item', () => {
    const s = marks.create();
    marks.press(s, order, 'd', shift);
    assert.deepEqual(marked(s), ['d']);
    marks.press(s, order, 'f', shift);
    assert.deepEqual(marked(s), ['d', 'e', 'f']);
});

test('a plain press on a marked item keeps the set until it ends as a click', () => {
    const s = marks.create();
    marks.press(s, order, 'b', plain);
    marks.press(s, order, 'd', shift);
    assert.equal(marks.press(s, order, 'c', plain), true);
    assert.deepEqual(marked(s), ['b', 'c', 'd']);
    marks.collapse(s, order, 'c');
    assert.deepEqual(marked(s), ['c']);
    // The range was folded before the cursor moved, so a later Shift+click
    // ranges from the pressed item.
    assert.equal(marks.press(s, order, 'a', plain), false);
});

test('a press on the marked set folds the range, so a drag keeps every item', () => {
    const s = marks.create();
    marks.press(s, order, 'b', plain);
    marks.press(s, order, 'e', shift);
    marks.press(s, order, 'c', plain);
    assert.deepEqual(marked(s), ['b', 'c', 'd', 'e']);
    assert.equal(s.anchor, 'c');
});

test('a right press keeps a marked set and replaces it from an unmarked item', () => {
    const s = marks.create();
    marks.press(s, order, 'a', plain);
    marks.press(s, order, 'c', ctrl);
    marks.press(s, order, 'c', plain, true);
    assert.deepEqual(marked(s), ['a', 'c']);
    marks.press(s, order, 'f', ctrl, true);
    assert.deepEqual(marked(s), ['f']);
});

test('arrow keys move a single mark and Shift extends from the anchor', () => {
    const s = marks.create();
    marks.move(s, order, 'b', false);
    marks.move(s, order, 'c', true);
    marks.move(s, order, 'e', true);
    assert.deepEqual(marked(s), ['b', 'c', 'd', 'e']);
    marks.move(s, order, 'a', true);
    assert.deepEqual(marked(s), ['a', 'b']);
    marks.move(s, order, 'h', false);
    assert.deepEqual(marked(s), ['h']);
});

test('Shift+arrow after Ctrl+A ranges from the cursor on top of everything', () => {
    const s = marks.create();
    marks.press(s, order, 'c', plain);
    marks.all(s, order);
    assert.deepEqual(marked(s), order);
    marks.move(s, order, 'd', true);
    assert.deepEqual(marked(s), order);
    assert.equal(s.anchor, 'c');
});

test('clear forgets the marks and the cursor', () => {
    const s = marks.create();
    marks.press(s, order, 'c', plain);
    marks.press(s, order, 'f', shift);
    marks.clear(s);
    assert.deepEqual(marked(s), []);
    assert.equal(s.cursor, '');
    marks.press(s, order, 'e', shift);
    assert.deepEqual(marked(s), ['e']);
});

test('items that leave the rows leave the selection, and the range is folded', () => {
    const s = marks.create();
    marks.press(s, order, 'b', plain);
    marks.press(s, order, 'e', shift);
    marks.prune(s, ['e', 'c', 'x', 'a']);
    assert.deepEqual(marked(s), ['e', 'c']);
    assert.equal(s.ranged, false);
    assert.equal(s.anchor, '');
    assert.equal(s.cursor, 'e');
    marks.prune(s, ['x']);
    assert.deepEqual(marked(s), []);
    assert.equal(s.cursor, '');
});

test('a plain marquee marks what it covers now, Shift adds and Ctrl toggles', () => {
    const s = marks.create();
    marks.marqueeStart(s, plain);
    marks.marqueeMove(s, order, ['b', 'c']);
    marks.marqueeMove(s, order, ['b', 'c', 'f']);
    marks.marqueeMove(s, order, ['c']);
    assert.deepEqual(marked(s), ['c']);
    marks.marqueeEnd(s);

    marks.marqueeStart(s, shift);
    marks.marqueeMove(s, order, ['c', 'd', 'e']);
    assert.deepEqual(marked(s), ['c', 'd', 'e']);
    marks.marqueeEnd(s);

    marks.marqueeStart(s, ctrl);
    marks.marqueeMove(s, order, ['e', 'f']);
    assert.deepEqual(marked(s), ['c', 'd', 'f']);
    marks.marqueeMove(s, order, []);
    assert.deepEqual(marked(s), ['c', 'd', 'e']);
    marks.marqueeEnd(s);
    assert.equal(s.base, null);
});

test('a marquee folds a Shift range into its base', () => {
    const s = marks.create();
    marks.press(s, order, 'a', plain);
    marks.press(s, order, 'c', shift);
    marks.marqueeStart(s, shift);
    marks.marqueeMove(s, order, ['g']);
    assert.deepEqual(marked(s), ['a', 'b', 'c', 'g']);
});

test('the marquee touches thumbnail squares and label rows, not empty cell space', () => {
    const cells = [
        { id: 'a', rects: [{ left: 27, top: 0, right: 139, bottom: 112 }, { left: 50, top: 116, right: 116, bottom: 140 }] },
        { id: 'b', rects: [{ left: 193, top: 0, right: 305, bottom: 112 }] },
    ];
    // Through the gap between the two thumbnails.
    assert.deepEqual([...marks.hits({ left: 145, top: 0, right: 185, bottom: 300 }, cells)], []);
    // Only the label row of the first.
    assert.deepEqual([...marks.hits({ left: 100, top: 130, right: 120, bottom: 200 }, cells)], ['a']);
    assert.deepEqual([...marks.hits({ left: 100, top: 50, right: 200, bottom: 60 }, cells)], ['a', 'b']);
    // Edges that only meet do not touch, and an empty band touches nothing.
    assert.deepEqual([...marks.hits({ left: 139, top: 0, right: 193, bottom: 50 }, cells)], []);
    assert.deepEqual([...marks.hits({ left: 60, top: 60, right: 60, bottom: 90 }, cells)], []);
});

test('autoscroll starts gently near an edge, speeds up with depth, and stops outside the zones', () => {
    const top = 90, bottom = 690, dt = 1 / 60;
    assert.equal(marks.autoscroll(0, 400, top, bottom, 200, false, dt), 0);
    // One 60 Hz tick from rest: Dolphin's 1 px.
    assert.equal(marks.autoscroll(0, bottom - 10, top, bottom, 200, false, dt), 60);
    let v = 0;
    for (let i = 0; i < 600; i++) v = marks.autoscroll(v, bottom + 200, top, bottom, 200, false, dt);
    assert.equal(v, marks.edgeMaxSpeed);
    // Just inside the zone the target is low, and slowing down is immediate.
    const near = marks.autoscroll(v, bottom - marks.edgeZone + 1, top, bottom, 200, false, dt);
    assert.ok(near > 0 && near < 300, `near ${near}`);
    // Upwards past the top is negative.
    assert.ok(marks.autoscroll(0, 20, top, bottom, -300, false, dt) < 0);
    // A reversal starts again from rest.
    assert.equal(marks.autoscroll(v, top + 10, top, bottom, -300, false, dt), -60);
});

test('until it has scrolled, autoscroll follows only the way the marquee is drawn', () => {
    const top = 90, bottom = 690, dt = 1 / 60;
    // Drawn upwards inside the bottom zone: no scrolling.
    assert.equal(marks.autoscroll(0, bottom - 10, top, bottom, -40, true, dt), 0);
    // A marquee barely drawn yet: none either.
    assert.equal(marks.autoscroll(0, bottom - 10, top, bottom, 3, true, dt), 0);
    assert.equal(marks.autoscroll(0, bottom - 10, top, bottom, 40, true, dt), 60);
});
