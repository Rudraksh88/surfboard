import assert from 'node:assert/strict';
import test from 'node:test';

import { dayMonth, dayMonthYear, localeWords, stamp } from './ui/settings/lib/dates.mjs';
import {
  escapeHtml,
  noticeParts,
  presetNames,
  presetRowSubtitle,
  presetSubtitle,
  savedWhen,
} from './ui/settings/lib/preset-label.mjs';

const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
// what localeWords(Qt.locale()) reads for LC_TIME en_US and en_IN
const US = { months: MONTHS, days: DAYS, dayFirst: false };
const IN = { months: MONTHS.map((m) => (m === 'Sep' ? 'Sept' : m)), days: DAYS, dayFirst: true };

// The date code reads local time: every case runs in three zones, one with
// a DST change inside the tested week (New York, 1 Nov 2026).
const ZONES = ['Asia/Kolkata', 'America/New_York', 'UTC'];
function inZones(name, body) {
  for (const zone of ZONES) {
    test(`${name} (${zone})`, () => {
      const before = process.env.TZ;
      process.env.TZ = zone;
      try {
        body();
      } finally {
        if (before === undefined) delete process.env.TZ;
        else process.env.TZ = before;
      }
    });
  }
}

test('locale words come from Qt\'s Locale: names and whether the day leads', () => {
  const fake = (pattern) => ({
    monthName: (month, format) => (format === 1 ? MONTHS[month] : `long ${month}`),
    dayName: (day, format) => (format === 0 ? DAYS[day] : `short ${day}`),
    dateFormat: (format) => (format === 1 ? pattern : 'dddd, MMMM d, yyyy'),
  });
  assert.deepEqual(localeWords(fake('M/d/yy')), US);
  assert.equal(localeWords(fake('dd/MM/yy')).dayFirst, true);
  assert.equal(localeWords(fake('yyyy/MM/dd')).dayFirst, false);
  assert.equal(localeWords(fake('d MM yyyy')).dayFirst, true);
});

inZones('recent saves read as words, older ones as dates', () => {
  const noon = new Date(2026, 7, 21, 12, 0, 0).getTime();
  const day = (n) => new Date(2026, 7, 21 - n, 12, 0, 0).getTime();
  assert.equal(savedWhen(noon - 60_000, noon, IN), 'today');
  assert.equal(savedWhen(day(1), noon, IN), 'yesterday');
  // inside the week the weekday alone places it (21 Aug 2026 is a Friday)
  assert.equal(savedWhen(day(3), noon, IN), 'Tuesday');
  assert.equal(savedWhen(day(6), noon, US), 'Saturday');
  assert.equal(savedWhen(day(7), noon, IN), '14 Aug');
  assert.equal(savedWhen(day(7), noon, US), 'Aug 14');
  assert.equal(savedWhen(new Date(2025, 8, 29, 9).getTime(), noon, IN), '29 Sept 2025');
  assert.equal(savedWhen(new Date(2025, 8, 29, 9).getTime(), noon, US), 'Sep 29, 2025');
  // a clock skewed into the future still reads as today
  assert.equal(savedWhen(noon + 60_000, noon, IN), 'today');
  assert.equal(savedWhen(0, noon, IN), '');
  assert.equal(savedWhen(Number.NaN, noon, IN), '');
  assert.equal(savedWhen(undefined, noon, IN), '');
});

inZones('day counts follow local midnights, not 24 h steps', () => {
  // 23:30 the day before is yesterday, 00:30 today is today
  const now = new Date(2026, 10, 2, 0, 45).getTime();
  assert.equal(savedWhen(new Date(2026, 10, 1, 23, 30).getTime(), now, US), 'yesterday');
  assert.equal(savedWhen(new Date(2026, 10, 2, 0, 30).getTime(), now, US), 'today');
  // across New York's fall-back night the day is 25 h long
  const after = new Date(2026, 10, 2, 10, 0).getTime();
  assert.equal(savedWhen(new Date(2026, 9, 31, 23, 0).getTime(), after, US), 'Saturday');
  assert.equal(savedWhen(new Date(2026, 9, 26, 1, 0).getTime(), after, US), 'Oct 26');
});

test('missing halves take their separator with them', () => {
  const noon = new Date(2026, 7, 21, 12).getTime();
  const yesterday = new Date(2026, 7, 20, 12).getTime();
  assert.equal(presetSubtitle({ saved_ms: yesterday, version: '0.1.0' }, noon, IN), 'Saved yesterday · v0.1.0');
  assert.equal(presetSubtitle({ saved_ms: yesterday, version: '' }, noon, IN), 'Saved yesterday');
  assert.equal(presetSubtitle({ saved_ms: null, version: '0.1.0' }, noon, IN), 'v0.1.0');
  assert.equal(presetSubtitle({ saved_ms: yesterday, version: '  ' }, noon, IN), 'Saved yesterday');
  assert.equal(presetSubtitle({}, noon, IN), '');
  assert.equal(presetSubtitle(null, noon, IN), '');
});

test('the active row says whether it still matches; the others where they came from', () => {
  const noon = new Date(2026, 7, 21, 12).getTime();
  const preset = { name: 'Night', saved_ms: new Date(2026, 7, 20, 12).getTime(), version: '0.1.0' };
  assert.equal(presetRowSubtitle(preset, true, false, noon, IN), 'Active');
  assert.equal(presetRowSubtitle(preset, true, true, noon, IN), 'Active · modified');
  assert.equal(presetRowSubtitle(preset, false, true, noon, IN), 'Saved yesterday · v0.1.0');
});

inZones('the build stamp is day, month and 24-hour time', () => {
  assert.equal(stamp(new Date(2026, 10, 3, 9, 5).getTime(), IN), '3 Nov, 09:05');
  assert.equal(stamp(new Date(2026, 10, 3, 9, 5).getTime(), US), 'Nov 3, 09:05');
  assert.equal(stamp(new Date(2026, 0, 21, 0, 7).getTime(), IN), '21 Jan, 00:07');
  assert.equal(stamp(new Date(2025, 7, 3, 23, 59).getTime(), US), 'Aug 3, 23:59');
  assert.equal(stamp(0, IN), 'unknown');
  assert.equal(stamp(null, US), 'unknown');
  const date = new Date(2026, 8, 7);
  assert.equal(dayMonth(date, IN), '7 Sept');
  assert.equal(dayMonthYear(date, US), 'Sep 7, 2026');
});

test('the notice splits at the last slash, which rides with the file name', () => {
  assert.deepEqual(noticeParts('Exported to ~/Downloads/Night.json'), { head: 'Exported to ~/Downloads', tail: '/Night.json' });
  assert.deepEqual(noticeParts('That file could not be read.'), { head: 'That file could not be read.', tail: '' });
  assert.deepEqual(noticeParts(''), { head: '', tail: '' });
  assert.deepEqual(noticeParts(undefined), { head: '', tail: '' });
});

test('rows are keyed by name; the folder is escaped for the rich footnote', () => {
  assert.deepEqual(presetNames([{ name: 'A' }, { name: 'B' }]), ['A', 'B']);
  assert.deepEqual(presetNames(null), []);
  assert.equal(escapeHtml('~/a & <b> "c"'), '~/a &amp; &lt;b&gt; &quot;c&quot;');
});
