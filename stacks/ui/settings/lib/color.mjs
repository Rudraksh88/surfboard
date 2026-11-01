// Hex <-> HSV for the colour picker. Ported from frontend/src/lib/color.js.
const HEX_COLOR = /^#?([0-9a-f]{6})$/i;

const clamp = (value, min, max) => Math.max(min, Math.min(max, value));

export function parseHexColor(value) {
  if (typeof value !== 'string') return null;
  const match = value.trim().match(HEX_COLOR);
  return match ? `#${match[1].toUpperCase()}` : null;
}

export function normalizeHexColor(value, fallback = '#000000') {
  return parseHexColor(value) ?? parseHexColor(fallback) ?? '#000000';
}

export function hexToRgb(value) {
  const hex = normalizeHexColor(value).slice(1);
  return {
    r: Number.parseInt(hex.slice(0, 2), 16),
    g: Number.parseInt(hex.slice(2, 4), 16),
    b: Number.parseInt(hex.slice(4, 6), 16),
  };
}

export function rgbToHex({ r, g, b }) {
  const channel = (value) => clamp(Math.round(Number(value) || 0), 0, 255)
    .toString(16)
    .padStart(2, '0');
  return `#${channel(r)}${channel(g)}${channel(b)}`.toUpperCase();
}

export function rgbToHsv({ r, g, b }) {
  const red = clamp(r, 0, 255) / 255;
  const green = clamp(g, 0, 255) / 255;
  const blue = clamp(b, 0, 255) / 255;
  const max = Math.max(red, green, blue);
  const min = Math.min(red, green, blue);
  const delta = max - min;
  let h = 0;

  if (delta > 0) {
    if (max === red) h = 60 * (((green - blue) / delta) % 6);
    else if (max === green) h = 60 * ((blue - red) / delta + 2);
    else h = 60 * ((red - green) / delta + 4);
  }

  if (h < 0) h += 360;
  return { h, s: max === 0 ? 0 : delta / max, v: max };
}

export function hexToHsv(value) {
  return rgbToHsv(hexToRgb(value));
}

export function hsvToRgb({ h, s, v }) {
  const hue = ((Number(h) || 0) % 360 + 360) % 360;
  const saturation = clamp(Number(s) || 0, 0, 1);
  const brightness = clamp(Number(v) || 0, 0, 1);
  const chroma = brightness * saturation;
  const section = hue / 60;
  const x = chroma * (1 - Math.abs((section % 2) - 1));
  const offset = brightness - chroma;
  let channels;

  if (section < 1) channels = [chroma, x, 0];
  else if (section < 2) channels = [x, chroma, 0];
  else if (section < 3) channels = [0, chroma, x];
  else if (section < 4) channels = [0, x, chroma];
  else if (section < 5) channels = [x, 0, chroma];
  else channels = [chroma, 0, x];

  return {
    r: (channels[0] + offset) * 255,
    g: (channels[1] + offset) * 255,
    b: (channels[2] + offset) * 255,
  };
}

export function hsvToHex(value) {
  return rgbToHex(hsvToRgb(value));
}
