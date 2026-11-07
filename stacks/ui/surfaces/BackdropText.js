// Text on a tooltip-style pill turns black over light backdrops, as the dock
// tooltip's does (docs/adaptive-dots.md, "Fan labels"). The same decision as
// src/bin/surfboard_tooltip/backdrop.rs (`next_dark`, `under_text`): keep
// the two in step. The dock's dots use their own thresholds
// (stacks/ui/dock/lib/vibrancy.mjs).

// Dark from this luma under the text, light again below LIGHT_BELOW
// (user-tuned for the dock tooltip, 2026-11-07).
var DARK_FROM = 0.62;
var LIGHT_BELOW = 0.50;

// The next dark state for text over `light` (luma under the text); an
// unknown reading (negative, missing) keeps the current one.
function nextDark(dark, light) {
    const l = Number(light);
    if (!isFinite(l) || l < 0) return Boolean(dark);
    return dark ? l >= LIGHT_BELOW : l >= DARK_FROM;
}

// What the text sits on: the pill's fill (r, g, b, a: 0..1, encoded) over
// the probed backdrop. An unknown backdrop stays unknown (-1).
function underText(backdrop, fill) {
    const b = Number(backdrop);
    if (!isFinite(b) || b < 0) return -1;
    const a = Math.min(1, Math.max(0, Number(fill.a)));
    const luma = 0.2126 * fill.r + 0.7152 * fill.g + 0.0722 * fill.b;
    return b * (1 - a) + luma * a;
}
