// The glass search field's drag physics (SearchField.qml,
// docs/settings-search.md), after iOS 26's Liquid Glass under a held finger:
// pressed and dragged, the glass follows the pointer on a rubber band,
// stretching along the drag and thinning across it; let go, it springs home
// and overshoots, the stretch flipping to the other side for a wobble.
//
// The followed offset is a rubber band of the drag, approaching `reach`, that
// tightens faster than Apple's (UIScrollView's c (1 - 1 / (x 0.55 / c + 1))),
// smoothed by the Grid pill's swell spring (450 / 19, damping ratio 0.45). The capsule's shape is
// then a pure function of that offset: it moves SHIFT of it and grows LEAD of
// it on the leading side, and its other dimension gives up SQUASH of the
// growth. Its ends stay capsule caps (the shader draws the new rectangle), so
// nothing is scaled.

export const SPRING = { stiffness: 450, damping: 19 };
// px the glass follows at most, across and along the pill (14 and 8 at
// first, which stretched into the sidebar's edges, halved, then 10 % less:
// user)
export const REACH = { x: 6.3, y: 3.6 };
// How the band gives and tightens: at offset o of reach c it gives
// RUBBER (1 - o / c)^(TIGHTEN + 1) px per px of drag. Apple's band is 0.55
// and 1; tighter for the user: 0.55 and 2 (174), then stiffer from the first
// px and tightening faster still, 0.5 and 3 (175).
export const RUBBER = 0.5;
export const TIGHTEN = 3;
export const SHIFT = 0.4;
export const LEAD = 0.6;
export const SQUASH = 0.35;
const SUBSTEP = 1 / 240;

// How far the glass follows a drag of `d` px: c (1 - (1 + n k x / c)^(-1/n)),
// the integral of the give above (k 0.55, n 1: Apple's band exactly).
export function rubber(d, reach, tighten = TIGHTEN, give = RUBBER) {
  if (reach <= 0 || d === 0) return 0;
  const n = tighten;
  return Math.sign(d) * reach * (1 - Math.pow(1 + n * Math.abs(d) * give / reach, -1 / n));
}

// The offset the glass springs towards: the rubber band of the drag while
// held, home otherwise.
export function target(held, dragX, dragY) {
  return held ? { x: rubber(dragX, REACH.x), y: rubber(dragY, REACH.y) } : { x: 0, y: 0 };
}

export function create() {
  return { x: 0, y: 0, vx: 0, vy: 0 };
}

// The state `dt` s on, springing towards `goal` ({ x, y }).
export function step(state, dt, goal) {
  let { x, y, vx, vy } = state;
  const steps = Math.max(1, Math.ceil(dt / SUBSTEP));
  const h = dt / steps;
  for (let i = 0; i < steps; i++) {
    vx += (-SPRING.stiffness * (x - goal.x) - SPRING.damping * vx) * h;
    vy += (-SPRING.stiffness * (y - goal.y) - SPRING.damping * vy) * h;
    x += vx * h;
    y += vy * h;
  }
  return { x, y, vx, vy };
}

export function atRest(state, goal) {
  return Math.abs(state.x - goal.x) < 0.01 && Math.abs(state.y - goal.y) < 0.01
    && Math.abs(state.vx) < 0.05 && Math.abs(state.vy) < 0.05;
}

// The capsule for an offset, as { x, y, width, height } against the resting
// one at (0, 0, width, height), and how far its centre moved with the
// drag's follow (`shiftX`, `shiftY`; the contents ride that much).
export function shape(state, width, height) {
  const growX = Math.abs(state.x) * LEAD;
  const growY = Math.abs(state.y) * LEAD;
  const w = Math.max(height, width + growX - growY * SQUASH);
  const h = Math.max(1, height + growY - growX * SQUASH);
  const shiftX = state.x * SHIFT;
  const shiftY = state.y * SHIFT;
  // the centre: the follow, and half the growth towards the leading side
  const cx = width / 2 + shiftX + Math.sign(state.x) * growX / 2;
  const cy = height / 2 + shiftY + Math.sign(state.y) * growY / 2;
  return { x: cx - w / 2, y: cy - h / 2, width: w, height: h, shiftX, shiftY };
}
