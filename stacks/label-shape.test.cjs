const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const vm = require('node:vm');
const shape = vm.createContext({});
vm.runInContext(readFileSync(`${__dirname}/ui/surfaces/LabelShape.js`, 'utf8'), shape);

// Monospace stand-ins for the label's FontMetrics: 7 px per character.
const measure = text => text.length * 7;
const elideMiddle = (text, width) => {
    const keep = Math.max(2, Math.floor(width / 7) - 1);
    const head = Math.ceil(keep / 2), tail = Math.floor(keep / 2);
    return text.slice(0, head) + '…' + text.slice(text.length - tail);
};
// Arrays from the vm context have another realm's prototype; copy them.
const wrap = (name, width = 140) => Array.from(shape.wrapName(name, width, measure, elideMiddle));

test('names that fit stay on one line', () => {
    assert.deepEqual(wrap('Serenity.jpg'), ['Serenity.jpg']);
    assert.deepEqual(wrap(''), ['']);
});

test('names wrap after punctuation or spaces, like Dolphin, and elide the rest in the middle', () => {
    const lines = wrap('flashphotaz_images_by_f1a5hph-d4a8r0v-pre.jpg');
    assert.equal(lines.length, 2);
    assert.equal(lines[0], 'flashphotaz_images_');
    assert.ok(measure(lines[1]) <= 140);
    assert.ok(lines[1].includes('…') && lines[1].endsWith('.jpg'));
    assert.deepEqual(wrap('Colossus of the Ocean Standard.jpg'), ['Colossus of the', 'Ocean Standard.jpg']);
});

test('a name without break opportunities breaks at the last character that fits', () => {
    const lines = wrap('a'.repeat(30) + '.zip');
    assert.equal(lines[0], 'a'.repeat(20));
    assert.equal(lines[1], 'a'.repeat(10) + '.zip');
});

test('the first line never ends with the space it wrapped at', () => {
    for (const name of ['aaaa bbbb cccc dddd eeee ffff gggg', 'x '.repeat(40)])
        for (const line of wrap(name)) assert.equal(line, line.trim());
});

const rect = (left, right, top) => ({ left, right, top, bottom: top + 21 });

test('edges closer than two radii snap to the wider row, others keep their shoulders', () => {
    const merged = shape.mergeEdges([rect(10, 90, 0), rect(14, 86, 17), rect(30, 70, 34)], 5);
    assert.deepEqual([merged[0].left, merged[0].right], [10, 90]);
    assert.deepEqual([merged[1].left, merged[1].right], [10, 90]); // 4 px < 10: merged
    assert.deepEqual([merged[2].left, merged[2].right], [30, 70]);  // 20 px: shoulder kept
});

test('merging repeats until every neighbouring edge is whole or merged', () => {
    const merged = shape.mergeEdges([rect(0, 100, 0), rect(6, 94, 17), rect(12, 88, 34), rect(18, 82, 51)], 5);
    for (let i = 0; i < merged.length - 1; i++) {
        for (const side of ['left', 'right']) {
            const diff = Math.abs(merged[i][side] - merged[i + 1][side]);
            assert.ok(diff < 0.01 || diff >= 10, `${side} ${i}: ${diff}`);
        }
    }
});

const corners = path => (path.match(/Q/g) || []).length;
const xs = path => path.match(/-?\d+(\.\d+)?/g).map(Number).filter((_, i) => i % 2 === 0);

test('one row is a rounded rectangle', () => {
    const path = shape.connectedPath([rect(0, 80, 0)], 5);
    assert.ok(path.startsWith('M 5 0') && path.endsWith('Z'));
    assert.equal(corners(path), 4);
});

test('the mockup label: two equal name rows, a narrow size row, a wider kind row', () => {
    const rows = shape.rowRects([
        { width: 126, top: 2, height: 17 }, { width: 124, top: 19, height: 17 },
        { width: 50, top: 36, height: 17 }, { width: 76, top: 53, height: 17 },
    ], 80, 7, 2);
    const path = shape.connectedPath(rows, 5);
    // Four outer corners plus two joints per side with two curves each.
    assert.equal(corners(path), 4 + 2 * 2 * 2);
    // Centred rows give a mirror-symmetric outline (the start point repeats
    // as the closing curve's end, so compare distinct coordinates).
    const unique = values => [...new Set(values)].sort((a, b) => a - b);
    const left = unique(xs(path).filter(x => x < 80).map(x => 80 - x));
    const right = unique(xs(path).filter(x => x > 80).map(x => x - 80));
    assert.deepEqual(left, right);
    // Nothing leaves the padded rows' bounds.
    for (const x of xs(path)) assert.ok(x >= 80 - 63 - 7 && x <= 80 + 63 + 7);
});
