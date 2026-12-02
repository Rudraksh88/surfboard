// The dock's dots and separator in the Grid's subdued vibrancy
// (stacks/native/vibrant.frag): premultiplied grey `lift` at alpha
// lift / 15.4, light added to the backdrop instead of white painted over it.
// Over a backdrop d that gives lift + d * (1 - lift / 15.4), where white at
// alpha w gave w + d * (1 - w).

// vibrant.frag's ratio of added light to alpha (MacWhiteLabel's subdued
// MultiEffect turns a fill of alpha a into grey 15.4 a at alpha a).
export const LIGHT_PER_ALPHA = 15.4;

// The plate brightness the matches are made at; the active dot's glow
// strength is matched at the same backdrop.
export const REFERENCE_BACKDROP = 0.3;

// The lift that shows as white at alpha `white` does over `backdrop`: same
// brightness there, lighter over brighter backdrops, darker over darker ones.
export function vibrantLift(white, backdrop = REFERENCE_BACKDROP) {
  const w = Math.min(1, Math.max(0, Number(white) || 0));
  const d = Math.min(1, Math.max(0, Number(backdrop) || 0));
  return w * (1 - d) / (1 - d / LIGHT_PER_ALPHA);
}

// The separator's line: as bright as white at 0.22 at rest, and lit (`lit`
// 0..1, while its menu is open or it is dragged) to the active dot's white.
export const SEPARATOR_WHITE = 0.22;
export const SEPARATOR_LIT_WHITE = 1;

export function separatorLift(lit) {
  const t = Math.min(1, Math.max(0, Number(lit) || 0));
  return vibrantLift(SEPARATOR_WHITE + t * (SEPARATOR_LIT_WHITE - SEPARATOR_WHITE));
}

// Over a light backdrop the dots and separator turn plus-darker instead
// (docs/adaptive-dots.md). Better Blur DX's backdrop probe reads the blurred
// plate behind them as luma 0..1. At 0.5 the active dot's light and dark
// marks are equally strong; a mark goes dark from DARK_FROM and light again
// below LIGHT_BELOW, so one near the line does not flicker.
export const DARK_FROM = 0.56;
export const LIGHT_BELOW = 0.44;

// The next dark state for a mark over `backdrop`; an unknown reading
// (negative, missing) keeps the current one.
export function nextDark(dark, backdrop) {
  const b = Number(backdrop);
  if (!Number.isFinite(b) || b < 0) return Boolean(dark);
  return dark ? b >= LIGHT_BELOW : b >= DARK_FROM;
}

// Plus-darker takes `amount` of light from the backdrop. Source-over can
// only scale it, so black at amount / backdrop does the same over the
// backdrop the probe read (and is solid black where the backdrop is darker
// than the amount, as plus-darker clamps at black). The amounts mirror the
// light marks' lifts: the dark mark is as strong as the light one was.
export function plusDarkerAlpha(amount, backdrop) {
  const k = Math.min(1, Math.max(0, Number(amount) || 0));
  const b = Number(backdrop);
  if (!Number.isFinite(b) || b <= k) return k > 0 ? 1 : 0;
  return k / b;
}

// The dark dots (user, 2026-11-07): the active dot solid black over any
// light backdrop; the others take a little less light than their light lift
// adds (0.26 for 0.321), a touch more transparent, so the two stay distinct.
export const DARK_INACTIVE = 0.26;

export function darkDotAlpha(active, backdrop) {
  return active ? 1 : plusDarkerAlpha(DARK_INACTIVE, backdrop);
}

// The backdrop a mark keeps for its dark look (plusDarkerAlpha). It only
// shapes a dark mark, so it is taken only while the mark is dark, and only
// when it moves by more than BACKDROP_STEP: a light mark never redraws for a
// reading, a dark one not for an invisible change (a step moves the dark
// dots by under 1/255 down to the lightest dark backdrop, LIGHT_BELOW).
export const BACKDROP_STEP = 0.005;

export function nextBackdrop(dark, current, reading) {
  const b = Number(reading);
  if (!dark || !Number.isFinite(b) || b < 0) return current;
  return !(current >= 0) || Math.abs(b - current) > BACKDROP_STEP ? b : current;
}
