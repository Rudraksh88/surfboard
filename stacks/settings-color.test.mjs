import assert from 'node:assert/strict';
import test from 'node:test';

import {
  hexToHsv,
  hsvToHex,
  normalizeHexColor,
  parseHexColor,
} from './ui/settings/lib/color.mjs';

test('hex colors are normalized without relying on a browser color input', () => {
  assert.equal(parseHexColor(' 3366cc '), '#3366CC');
  assert.equal(parseHexColor('#aBcDeF'), '#ABCDEF');
  assert.equal(parseHexColor('#1234'), null);
  assert.equal(normalizeHexColor('invalid', '#112233'), '#112233');
});

test('HSV conversion produces the expected primary colors', () => {
  assert.equal(hsvToHex({ h: 0, s: 1, v: 1 }), '#FF0000');
  assert.equal(hsvToHex({ h: 120, s: 1, v: 1 }), '#00FF00');
  assert.equal(hsvToHex({ h: 240, s: 1, v: 1 }), '#0000FF');
  assert.equal(hsvToHex({ h: 42, s: 0, v: 0.5 }), '#808080');
});

test('hex colors survive an HSV round trip', () => {
  for (const color of ['#000000', '#FFFFFF', '#3366CC', '#C04A72', '#18A999']) {
    assert.equal(hsvToHex(hexToHsv(color)), color);
  }
});
