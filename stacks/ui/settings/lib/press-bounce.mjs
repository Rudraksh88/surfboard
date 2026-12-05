// The search field's grow bounce (SearchField.qml, docs/settings-search.md):
// pressed, the pill's scale springs towards 1 + GROW; let go, back to 1,
// through a small undershoot. The spring is the Grid header pill's swell
// (SplitMotion.js swellSpring, fitted to the user's reference film: damping
// ratio 0.45). A 60 to 100 ms tap peaks at 1.028 to 1.041; a held press at
// 1.048, 163 ms in; the release undershoots to about 0.99.

export const SPRING = { stiffness: 450, damping: 19 };
export const GROW = 0.04;
// A focus from the keyboard (Ctrl+F, /) bounces as a tap held this long, s.
export const TAP_HOLD = 0.08;
// longest sub-step, s
const SUBSTEP = 1 / 240;

export function create() {
  return { scale: 1, velocity: 0 };
}

export function target(pressed) {
  return pressed ? 1 + GROW : 1;
}

// The state `dt` s on, springing towards `goal` (semi-implicit Euler in
// sub-steps, so a long frame cannot fling it).
export function step(state, dt, goal) {
  let { scale, velocity } = state;
  const steps = Math.max(1, Math.ceil(dt / SUBSTEP));
  const h = dt / steps;
  for (let i = 0; i < steps; i++) {
    velocity += (-SPRING.stiffness * (scale - goal) - SPRING.damping * velocity) * h;
    scale += velocity * h;
  }
  return { scale, velocity };
}

export function atRest(state, goal) {
  return Math.abs(state.scale - goal) < 1e-4 && Math.abs(state.velocity) < 1e-3;
}
