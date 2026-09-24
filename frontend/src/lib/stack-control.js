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
