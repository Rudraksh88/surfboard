// Scroll dressing for the section column (frontend settings/scroll-fx.js and
// OverlayScrollbar.svelte): edge fades fed continuously by the scroll
// position, lerped wheel scrolling stepped once per frame, and the overlay
// scrollbar's geometry.

export const FADE_RANGE = 44;
export const LERP = 0.16;
// Px per wheel notch as WebKit scrolls a page (Qt reports 120 per notch).
const NOTCH_PX = 40;

// 0..1 strength of the top and bottom fades.
export function fades(scrollTop, scrollHeight, clientHeight) {
  const max = scrollHeight - clientHeight;
  return {
    top: Math.max(0, Math.min(1, scrollTop / FADE_RANGE)),
    bottom: Math.min(1, Math.max(0, max - scrollTop) / FADE_RANGE),
  };
}

// One wheel event's new target; `pixels` is the device's pixel delta (a
// touchpad), else `angle` in eighths of a degree (a wheel).
export function wheelTarget(target, pixels, angle, max) {
  const delta = pixels !== 0 ? -pixels : -angle / 120 * NOTCH_PX;
  return Math.max(0, Math.min(max, target + delta));
}

// One frame of the lerp towards `target`; done when within half a px.
export function lerpStep(current, target) {
  const next = current + (target - current) * LERP;
  if (Math.abs(target - next) < 0.5) return { value: target, done: true };
  return { value: next, done: false };
}

// The overlay scrollbar's thumb inside a track inset 2 px from the scroller.
export function scrollbar(scrollTop, scrollHeight, clientHeight) {
  const track = clientHeight - 4;
  const height = Math.max(28, (clientHeight / scrollHeight) * track);
  const range = scrollHeight - clientHeight;
  return {
    scrollable: scrollHeight > clientHeight + 1,
    track: track,
    thumb: height,
    thumbTop: range > 0 ? ((track - height) * scrollTop) / range : 0,
  };
}

// A thumb drag of `dy` px from `startTop` as a scroll position.
export function dragScroll(startTop, dy, scrollHeight, clientHeight, track, thumb) {
  const travel = track - thumb;
  if (travel <= 0) return startTop;
  return startTop + (dy * (scrollHeight - clientHeight)) / travel;
}
