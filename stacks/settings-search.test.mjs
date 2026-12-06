import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';

import { SECTIONS, GROUPS, entries } from './ui/settings/lib/settings-index.mjs';
import { normalize, queryWords, scoreWord, search, TIER } from './ui/settings/lib/settings-search.mjs';

const ui = new URL('./ui/settings/', import.meta.url);
const read = path => readFileSync(new URL(path, ui), 'utf8');
const index = entries();
const top = (query, n = 3) => search(index, query).slice(0, n).map(r => r.entry.id);

test('text is folded to plain lower-case words', () => {
  assert.equal(normalize('Arrow half-width'), 'arrow half width');
  assert.equal(normalize('Top & bottom'), 'top and bottom');
  assert.equal(normalize('Popup timing…'), 'popup timing');
  assert.equal(normalize('Colour'), 'color');
  assert.equal(normalize('Grey  Café'), 'gray cafe');
  assert.deepEqual(queryWords('  Edge   SPAN '), ['edge', 'span']);
  assert.deepEqual(queryWords(' … '), []);
});

test('a typed word scores by how it meets a word', () => {
  const t = normalize('Sharp rim intensity');
  assert.ok(scoreWord('rim', t) >= TIER.exact && scoreWord('rim', t) < TIER.exact + 10);
  assert.ok(scoreWord('inten', t) >= TIER.prefix && scoreWord('inten', t) < TIER.exact);
  assert.ok(scoreWord('tens', t) >= TIER.inside && scoreWord('tens', t) < TIER.prefix);
  assert.ok(scoreWord('sr', t) >= TIER.initials && scoreWord('sr', t) < TIER.inside);
  assert.ok(scoreWord('shrp', t) >= TIER.spelled && scoreWord('shrp', t) < TIER.initials);
  // a letter alone only starts a word; two only start words or runs from one
  assert.equal(scoreWord('h', t), 0);
  assert.ok(scoreWord('s', t) > 0);
  assert.equal(scoreWord('hr', t), 0);
  // letters spelled across words need each run to start one
  assert.equal(scoreWord('har', normalize('Show all records')), 0);
});

test('long texts take only whole, started or inner words', () => {
  const hint = normalize('How far the crisp highlight extends inward');
  assert.ok(scoreWord('crisp', hint, { loose: false }) > 0);
  assert.ok(scoreWord('high', hint, { loose: false }) > 0);
  assert.equal(scoreWord('hfc', hint, { loose: false }), 0);
  assert.equal(scoreWord('crsp', hint, { loose: false }), 0);
});

test('one typo matches only when asked, for words of four letters or more', () => {
  const t = normalize('Magnification');
  assert.equal(scoreWord('magnifiaction', t), 0);
  assert.equal(scoreWord('magnifiaction', t, { typos: true }), TIER.typo);
  // a word still being typed, with a typo in it
  assert.equal(scoreWord('mganif', t, { typos: true }), TIER.typo);
  assert.equal(scoreWord('mgn', normalize('Man'), { typos: true }), 0);
  assert.equal(scoreWord('xyzzy', t, { typos: true }), 0);
});

test('labels outrank synonyms, hints and the group they sit in', () => {
  assert.equal(top('mag', 1)[0], 'layout/Icons/Magnification');
  assert.deepEqual(top('zoom', 2), ['layout/Icons/Zoom spread', 'layout/Icons/Magnification']);
  assert.equal(top('edge span', 1)[0], 'behavior/Visibility/Edge span');
  assert.equal(top('edge s', 1)[0], 'behavior/Visibility/Edge span');
  assert.equal(top('tooltip', 1)[0], 'appearance/Tooltip');
  assert.equal(top('tooltip radius', 1)[0], 'appearance/Tooltip/Body radius');
  assert.equal(top('grid', 1)[0], 'stacks/Grid');
  assert.equal(top('restart', 1)[0], 'advanced/Maintenance/Restart Surfboard');
  assert.equal(top('autohide', 1)[0], 'behavior/Visibility/Behavior mode');
  assert.equal(top('colour', 1)[0], 'appearance/Dock plate/Background color');
});

test('a group or section name narrows but does not match a row alone', () => {
  const ids = search(index, 'tooltip').map(r => r.entry.id);
  // rows whose own words say tooltip match; the rest of the group does not
  assert.ok(ids.includes('appearance/Tooltip/Show tooltips'));
  assert.ok(!ids.includes('appearance/Tooltip/Edge feather'));
  assert.ok(search(index, 'tooltip feather').some(r => r.entry.id === 'appearance/Tooltip/Edge feather'));
  assert.ok(!search(index, 'thumbnails feather').some(r => r.entry.id === 'appearance/Tooltip/Edge feather'));
});

test('typos rank below clean matches and only where nothing is clean', () => {
  assert.equal(top('magnifiaction', 1)[0], 'layout/Icons/Magnification');
  assert.equal(top('edge spna', 1)[0], 'behavior/Visibility/Edge span');
  // "hide" matches cleanly, so "side" is not taken as its typo
  assert.ok(!search(index, 'hide').some(r => r.entry.label === 'Sides'));
  assert.deepEqual(search(index, 'qwertyuiop'), []);
  assert.deepEqual(search(index, ''), []);
});

test('results keep page order among equals and stop at the limit', () => {
  const colors = search(index, 'background color').filter(r => r.entry.label === 'Background color');
  assert.deepEqual(colors.map(r => r.entry.group),
    ['Dock plate', 'Counter badges', 'Tooltip', 'Popup appearance', 'Grid']);
  assert.equal(search(index, 'e', 5).length, 5);
});

test('every entry has a lasting, unique id and every via names a row in its group', () => {
  const ids = new Set();
  for (const entry of index) {
    assert.ok(!ids.has(entry.id), `duplicate ${entry.id}`);
    ids.add(entry.id);
  }
  for (const section of SECTIONS) {
    for (const group of GROUPS[section.id]) {
      const labels = new Set(group.rows.map(row => row.label));
      for (const row of group.rows)
        for (const via of row.via || []) assert.ok(labels.has(via), `${section.id}/${group.title}/${row.label} via ${via}`);
    }
  }
});

// The index against the section files: group titles in order, and every row
// label written there as a literal, both ways. A row's label written as an
// expression (a preset's name, a status line) is out of reach; its index
// row names the literal it is built from below.
const FILES = {
  appearance: 'AppearanceSection.qml', layout: 'LayoutSection.qml', behavior: 'BehaviorSection.qml',
  previews: 'PreviewsSection.qml', files: 'FilesSection.qml', stacks: 'StacksSection.qml',
  presets: 'PresetsSection.qml', advanced: 'AdvancedSection.qml', updates: 'UpdatesSection.qml',
};
// row labels (not a pop-up's option labels)
const LABEL = /(?<!value:\s*"[^"]*",\s*)\blabel:\s*"([^"]*)"/g;

function rowLabels(text) {
  const out = [];
  for (const line of text.split('\n')) {
    if (/\bOutlineStyleRow\s*\{/.test(line)) out.push('Outline style');
    for (const m of line.matchAll(LABEL)) out.push(m[1]);
  }
  return out;
}

// PlateRows' labels as one use of it shows them: its two optional rows go
// with `blurRadius: false` and `radiusRow: false` in that use's block.
function plateLabels(block) {
  return rowLabels(read('sections/PlateRows.qml')).filter(label =>
    !(label === 'Blur radius' && /\bblurRadius:\s*false/.test(block))
    && !(label === 'Corner radius' && /\bradiusRow:\s*false/.test(block)));
}

// The block from `lines[from]`'s opening brace to its closing one.
function blockFrom(lines, from) {
  let depth = 0;
  const out = [];
  for (let i = from; i < lines.length; i++) {
    out.push(lines[i]);
    for (const c of lines[i]) depth += c === '{' ? 1 : c === '}' ? -1 : 0;
    if (depth <= 0 && i > from) break;
  }
  return out.join('\n');
}

function parseSection(text) {
  const lines = text.split('\n');
  const groups = [];
  lines.forEach((line, i) => {
    const title = line.match(/^\s*title:\s*"([^"]*)"/);
    if (title) {
      groups.push({ title: title[1], labels: [] });
      return;
    }
    if (groups.length === 0) return;
    const labels = groups[groups.length - 1].labels;
    if (/\bPlateRows\s*\{/.test(line)) labels.push(...plateLabels(blockFrom(lines, i)));
    labels.push(...rowLabels(line));
  });
  return groups;
}

// index rows whose page label is not a literal in the section file
const DYNAMIC = {
  'advanced/Status': 'lib/diagnostics.mjs',
};

test('the index matches the section files', () => {
  assert.deepEqual(Object.keys(FILES), SECTIONS.map(s => s.id));
  for (const [id, file] of Object.entries(FILES)) {
    const text = read(`sections/${file}`);
    const parsed = parseSection(text);
    const indexed = GROUPS[id];
    assert.deepEqual(indexed.map(g => g.title), parsed.map(g => g.title), `${file}: group titles`);
    indexed.forEach((group, i) => {
      const onPage = new Set(parsed[i].labels);
      const inIndex = new Set(group.rows.map(row => row.label));
      for (const label of onPage) assert.ok(inIndex.has(label), `${file}: "${group.title}" row "${label}" is not indexed`);
      for (const row of group.rows) {
        const where = `${id}/${group.title}`;
        if (row.find) {
          assert.ok(text.includes(`"${row.find}"`), `${where}: button "${row.find}" is not in ${file}`);
        } else if (DYNAMIC[where]) {
          assert.ok(read(DYNAMIC[where]).includes(`'${row.label}'`), `${where}: "${row.label}" is not in ${DYNAMIC[where]}`);
        } else {
          assert.ok(onPage.has(row.label), `${where}: indexed row "${row.label}" is not on the page`);
        }
      }
    });
  }
});

// A fake page: items with children and parents, as QML's.
function node(props, kids = []) {
  const item = Object.assign({ visible: true, children: kids }, props);
  for (const kid of kids) kid.parent = item;
  return item;
}

test('a result finds its row, the row that would show it, or its group', async () => {
  const { findTarget, rowOf } = await import('./ui/settings/lib/search-target.mjs');
  const mode = node({ label: 'Behavior mode' }, [node({ text: 'Behavior mode' })]);
  const clearance = node({ label: 'Dodge clearance', visible: false });
  const restart = node({ text: 'Restart Surfboard' });
  const buttons = node({}, [restart]);
  const card = node({}, [mode, clearance, buttons]);
  const box = node({}, [card]);
  const group = node({ title: 'Visibility', card }, [node({ text: 'Visibility' }), box]);
  const page = node({}, [group]);
  const entry = (label, extra) => Object.assign({ kind: 'row', group: 'Visibility', label, via: [] }, extra);

  assert.deepEqual(findTarget(page, entry('Behavior mode')), { item: mode, kind: 'row' });
  // hidden: the first row of its via that shows
  assert.deepEqual(findTarget(page, entry('Dodge clearance', { via: ['Match dock width', 'Behavior mode'] })),
    { item: mode, kind: 'via' });
  // a button: the card's child it sits in
  assert.deepEqual(findTarget(page, entry('Restart Surfboard', { find: 'Restart Surfboard' })),
    { item: buttons, kind: 'row' });
  assert.equal(rowOf(restart, card), buttons);
  // nothing shown by that name: the group's card box; no group: nothing
  assert.deepEqual(findTarget(page, entry('Edge span')), { item: box, kind: 'group' });
  assert.deepEqual(findTarget(page, { kind: 'group', group: 'Visibility' }), { item: box, kind: 'group' });
  assert.equal(findTarget(page, entry('Behavior mode', { group: 'Timing' })), null);
  assert.equal(findTarget(page, { kind: 'section', group: '' }), null);
  assert.equal(findTarget(null, entry('Behavior mode')), null);
});

test('a press grows the field and letting go bounces it back', async () => {
  const Bounce = await import('./ui/settings/lib/press-bounce.mjs');
  const run = (hold, total = 0.8, frame = 1 / 60) => {
    let s = Bounce.create(), t = 0, peak = 1, low = 1;
    while (t < total) {
      const held = t < hold;
      s = Bounce.step(s, frame, Bounce.target(held));
      t += frame;
      peak = Math.max(peak, s.scale);
      if (!held) low = Math.min(low, s.scale);
    }
    return { s, peak, low };
  };
  // a tap: a few per cent up, a small undershoot, home again
  const tap = run(0.08);
  assert.ok(tap.peak > 1.025 && tap.peak < 1.045, `tap peak ${tap.peak}`);
  assert.ok(tap.low < 1 && tap.low > 0.985, `tap undershoot ${tap.low}`);
  assert.ok(Bounce.atRest(tap.s, 1));
  // held: it settles at the grown size, past it on the way
  const held = run(10, 1);
  assert.ok(Bounce.atRest(held.s, 1 + Bounce.GROW));
  assert.ok(held.peak > 1 + Bounce.GROW && held.peak < 1.05);
  // a long frame takes sub-steps rather than flinging it
  const long = Bounce.step(Bounce.create(), 0.05, Bounce.target(true));
  const fine = [0, 1, 2, 3, 4].reduce(s => Bounce.step(s, 0.01, Bounce.target(true)), Bounce.create());
  assert.ok(Math.abs(long.scale - fine.scale) < 0.002);
});

test('a drag pulls the glass to its reach at the window edge and it wobbles home', async () => {
  const Drag = await import('./ui/settings/lib/glass-drag.mjs');
  // the follow: nothing at the press, all of the reach at the window's edge
  // (and past it), easing out on the way, either direction alike
  assert.equal(Drag.follow(0, 600, 6.3), 0);
  assert.equal(Drag.follow(600, 600, 6.3), 6.3);
  assert.equal(Drag.follow(900, 600, 6.3), 6.3);
  assert.equal(Drag.follow(-300, 600, 6.3), -Drag.follow(300, 600, 6.3));
  assert.ok(Math.abs(Drag.follow(300, 600, 6.3) - 6.3 * 0.75) < 1e-9);
  // it gives less the further it is stretched
  const give = d => Drag.follow(d + 1, 600, 6.3) - Drag.follow(d, 600, 6.3);
  assert.ok(give(0) > give(200) && give(200) > give(400) && give(400) > give(598));
  // the room is the window's: across, the wider side's both ways; up and
  // down, each its own
  const room = { left: 100, right: 700, up: 120, down: 560 };
  assert.equal(Drag.target(true, -100, 0, room).x, -Drag.target(true, 100, 0, room).x);
  assert.ok(Drag.target(true, -100, 0, room).x > -Drag.REACH.x / 2);
  assert.equal(Drag.target(true, -700, 0, room).x, -Drag.REACH.x);
  assert.equal(Drag.target(true, 0, -120, room).y, -Drag.REACH.y);
  assert.deepEqual(Drag.target(false, 300, 300, room), { x: 0, y: 0 });
  // at rest the capsule is the field's
  assert.deepEqual(Drag.shape(Drag.create(), 219, 32), { x: 0, y: 0, width: 219, height: 32, shiftX: 0, shiftY: 0 });

  // held at the right edge: it settles at its reach, stretched, thinner
  let s = Drag.create();
  const held = Drag.target(true, 700, 0, room);
  for (let i = 0; i < 120; i++) s = Drag.step(s, 1 / 60, held);
  assert.ok(Drag.atRest(s, held));
  const pulled = Drag.shape(s, 219, 32);
  assert.ok(pulled.width > 219 + 3.5 && pulled.height < 32 - 1.2, JSON.stringify(pulled));
  // the leading end moves further than the trailing end, both the drag's way
  const lead = pulled.x + pulled.width - 219, trail = pulled.x;
  assert.ok(lead > trail && trail > 0, `${lead} ${trail}`);
  assert.ok(pulled.shiftX > 0 && pulled.shiftY === 0);

  // let go: it overshoots home (the stretch flips side), then rests
  let overshoot = 0;
  for (let i = 0; i < 120; i++) {
    s = Drag.step(s, 1 / 60, Drag.target(false, 0, 0, room));
    overshoot = Math.min(overshoot, s.x);
  }
  assert.ok(overshoot < -0.5, `overshoot ${overshoot}`);
  assert.ok(Drag.atRest(s, { x: 0, y: 0 }));

  // dragged to the bottom edge: taller, narrower, a shorter reach
  let v = Drag.create();
  const down = Drag.target(true, 0, 560, room);
  for (let i = 0; i < 120; i++) v = Drag.step(v, 1 / 60, down);
  const pushed = Drag.shape(v, 219, 32);
  assert.ok(pushed.height > 32 && pushed.width < 219 && Math.abs(v.y - Drag.REACH.y) < 0.05);
});

test('the contents ride the glass home but not its recoil', async () => {
  const Ride = await import('./ui/settings/lib/content-ride.mjs');
  const Bounce = await import('./ui/settings/lib/press-bounce.mjs');
  // a 80 ms tap, frame by frame
  let b = Bounce.create(), r = Ride.create(), t = 0;
  const shown = [], glass = [];
  while (t < 1) {
    const held = t < 0.08;
    b = Bounce.step(b, 1 / 120, Bounce.target(held));
    const out = Ride.ride(r, b.scale, 1, held, 0.002);
    r = out.state;
    shown.push(out.shown);
    glass.push(b.scale);
    t += 1 / 120;
  }
  assert.ok(Math.max(...shown) > 1.02, 'rode the grow');
  assert.ok(Math.min(...glass) < 0.995, 'the glass recoiled');
  assert.ok(shown.every(v => v >= 1), 'the contents did not');
  const home = shown.indexOf(1, 1);
  assert.ok(home > 0 && shown.slice(home).every(v => v === 1), 'and held still once home');
  // let go at rest, or within the snap: home at once
  assert.equal(Ride.ride({ home: false, side: 0 }, 1.001, 1, false, 0.002).shown, 1);
  // held, it follows whatever the glass does
  assert.equal(Ride.ride(Ride.create(), 0.97, 1, true, 0.002).shown, 0.97);
});
