// The startup reveal's watchdog (Startup.qml, docs/qml-dock-port.md release
// 102). Twice after installing release 101, a dock that started hidden
// revealed its plate but never its icons: the startup reveal had not begun,
// and nothing logged why. The normal path begins within a few frames once the
// dock is on screen with everything the reveal waits for; if that state lasts
// WATCHDOG_MS, the watchdog runs the reveal itself and logs the gate.

export const WATCHDOG_MS = 1000;

/// Whether the dock is on screen, at rest, with everything the startup reveal
/// waits for (tiles, a settled row), yet the reveal has neither begun nor
/// finished. Only an active, bounded stacking wait suspends the watchdog.
/// A shown plate alone does not imply such a wait: the hidden warm-up shows
/// the plate without scheduling one.
export function watchdogEligible(state) {
  return !state.done && !state.reveal && Boolean(state.ready) && state.tiles > 0
    && Boolean(state.slideReady) && !state.hidden && !state.sliding
    && !state.stackWaiting;
}

const GATE_KEYS = [
  'step', 'attempt', 'evaluations', 'mounted', 'pending', 'decoded', 'decoding', 'waiters',
  'layoutSignaled', 'plateShown', 'ready', 'tiles', 'slideReady', 'stacked',
  'stackWaiting', 'hidden', 'sliding', 'frameQueue',
];

/// The gate's state as one `key=value` line, keys in a fixed order (missing
/// ones read `?`), for the watchdog's warning and the reveal debug trace.
export function gateLine(state) {
  return GATE_KEYS.map(key => {
    const value = state[key];
    return `${key}=${value === undefined || value === null ? '?' : value}`;
  }).join(' ');
}
