// How much a reorder landing still moves (stacks/ui/dock/Reorder.qml), as the
// light a dragged separator keeps until its spring settles (DragFollower).
// The follower travels `extent` px times the damped response, whose swings
// stay under exp(-zeta omega t) / sqrt(1 - zeta^2). The motion left is that
// bound above its value at the spring's end, where the follower hands over:
// a far drag swings on long after a near one, and either reaches 0 exactly
// at the end. Fully lit while over SETTLE_LIT_PX, out under SETTLE_OFF_PX,
// smoothstepped between.

export const SETTLE_LIT_PX = 6;
export const SETTLE_OFF_PX = 1;

export function swingBound(seconds, zeta, omega) {
  return Math.exp(-zeta * omega * seconds) / Math.sqrt(1 - zeta * zeta);
}

// The px a landing can move: the follower's travel plus its size change.
export function landingExtent(startX, startY, endX, endY, startScale, restScale, size) {
  return Math.hypot(startX - endX, startY - endY) + Math.abs(startScale - restScale) * size;
}

// 0..1 at `elapsedMs` into `spring` ({ duration ms, zeta, omega, extent px }).
export function settleLevel(elapsedMs, spring) {
  const end = spring.duration / 1000;
  const t = Math.min(end, Math.max(0, elapsedMs / 1000));
  const left = spring.extent * (swingBound(t, spring.zeta, spring.omega) - swingBound(end, spring.zeta, spring.omega));
  const k = Math.min(1, Math.max(0, (left - SETTLE_OFF_PX) / (SETTLE_LIT_PX - SETTLE_OFF_PX)));
  return k * k * (3 - 2 * k);
}
