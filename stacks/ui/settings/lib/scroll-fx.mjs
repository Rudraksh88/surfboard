// Scroll dressing for the section column (frontend settings/scroll-fx.js and
// OverlayScrollbar.svelte): edge fades fed continuously by the scroll
// position, and the overlay scrollbar's geometry. The scrolling itself is the
// Grid's (MomentumFlickable in the native module).

export const FADE_RANGE = 44;

// 0..1 strength of the top and bottom fades.
export function fades(scrollTop, scrollHeight, clientHeight) {
  const max = scrollHeight - clientHeight;
  return {
    top: Math.max(0, Math.min(1, scrollTop / FADE_RANGE)),
    bottom: Math.min(1, Math.max(0, max - scrollTop) / FADE_RANGE),
  };
}

// The overlay scrollbar's thumb inside a track inset 2 px from the scroller.
// Past either end (a rubber band) the thumb shortens by as much, down to
// MIN_SQUEEZED, against that end of the track, as macOS's does.
const MIN_THUMB = 28;
const MIN_SQUEEZED = 10;
export function scrollbar(scrollTop, scrollHeight, clientHeight) {
  const track = clientHeight - 4;
  const full = Math.max(MIN_THUMB, (clientHeight / scrollHeight) * track);
  const range = scrollHeight - clientHeight;
  const over = Math.max(0, -scrollTop, scrollTop - Math.max(0, range));
  const height = Math.max(Math.min(full, MIN_SQUEEZED), full - over);
  const within = Math.max(0, Math.min(range, scrollTop));
  const top = range > 0 ? ((track - full) * within) / range : 0;
  return {
    scrollable: scrollHeight > clientHeight + 1,
    track: track,
    thumb: height,
    // squeezed from the far side: its end stays put
    thumbTop: scrollTop > range && range > 0 ? top + full - height : top,
  };
}

// A thumb drag of `dy` px from `startTop` as a scroll position.
export function dragScroll(startTop, dy, scrollHeight, clientHeight, track, thumb) {
  const travel = track - thumb;
  if (travel <= 0) return startTop;
  return startTop + (dy * (scrollHeight - clientHeight)) / travel;
}
