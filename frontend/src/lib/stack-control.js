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

// The open stack's pointer follows its folder tile's live (magnified) centre,
// as a menu's and the thumbnail popup's do; the body keeps its resting anchor.
// `follow` names the folder as the open request goes out (the host's report
// comes later) and on every report; a new folder always gets its first
// position. `next` returns the offset to send, in quarter-pixel steps, or null
// when nothing is open, the tile is gone, or the step would be a no-op.
export function createStackAnchor() {
  let key = null;
  let last = null;
  return {
    follow(id) {
      if (id === key) return;
      key = id ?? null;
      last = null;
    },
    get key() { return key; },
    next(offsets) {
      if (key === null) return null;
      const raw = offsets.get(key);
      if (!Number.isFinite(raw)) return null;
      const offset = Math.round(raw * 4) / 4;
      if (offset === last) return null;
      last = offset;
      return offset;
    },
  };
}
