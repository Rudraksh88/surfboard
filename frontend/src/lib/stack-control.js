// A folder pin shows the close arrow while its stack is open. The host clears
// `pin` as soon as closing starts, so the arrow reverts immediately and a click
// during the close animation reopens the stack (the helper reverses it). That
// keeps rapid open/close symmetric with the folder icon's own toggle.
//
// A press on the arrow is captured: if the stack finishes dismissing between
// press and release (focus loss, Escape), the release must still mean close,
// never a reopen.
export function createStackControl() {
  let pin = null;
  let pressed = null;
  return {
    update(state) {
      pin = state.open ? (state.pin ?? null) : null;
      return pin;
    },
    press(id) {
      pressed = id && id === pin ? id : null;
      return pressed !== null;
    },
    // True when a click on `id` should close. Clears the arrow at once; the
    // host's closing report confirms it a few milliseconds later.
    takeClose(id) {
      const close = Boolean(id && (id === pin || id === pressed));
      pressed = null;
      if (close) pin = null;
      return close;
    },
    cancelPress() { pressed = null; },
  };
}

// True when a tooltip centred at `cx` with width `w` would overlap the open
// stack's zone, both in screen-centre coordinates, within `gap` px. The host
// sends the zone only while a stack owns the space above the dock.
export function tooltipOverlapsStack(cx, w, zone, gap = 8) {
  if (!Array.isArray(zone) || zone.length !== 2) return false;
  return cx + w / 2 + gap > zone[0] && cx - w / 2 - gap < zone[1];
}
