// The WebKit dock's CSS keyframe animations as data, played the way CSS plays
// them (docs/qml-dock-parity.md sections 0, 10b, 11 and 12):
//
// - a timing function applies to each keyframe interval, not to the whole
//   animation; a keyframe's own function governs the interval it starts, the
//   element's (the rule's) governs the rest;
// - a property interpolates only between the keyframes that list it;
// - iterations repeat from 0; `both`/`forwards` hold the last keyframe after
//   the end, and an animation without a fill ends at the underlying value.
//
// Values are numbers or functions of the tile's live variables
// (`{ rise, size }`: App.svelte's --bounce-rise and --icon-size), evaluated
// per frame as the CSS variables are. Transforms are translate3d(0, ty, 0)
// scale(sx, sy) and interpolate per component, as CSS does for matching
// function lists.

// WebKit's UnitBezier: Newton iterations on x, bisection as a fallback.
export function cubicBezier(x1, y1, x2, y2) {
  const cx = 3 * x1, bx = 3 * (x2 - x1) - cx, ax = 1 - cx - bx;
  const cy = 3 * y1, by = 3 * (y2 - y1) - cy, ay = 1 - cy - by;
  const sampleX = t => ((ax * t + bx) * t + cx) * t;
  const sampleY = t => ((ay * t + by) * t + cy) * t;
  const slopeX = t => (3 * ax * t + 2 * bx) * t + cx;
  const solveX = (x) => {
    let t = x;
    for (let i = 0; i < 8; i++) {
      const error = sampleX(t) - x;
      if (Math.abs(error) < 1e-7) return t;
      const slope = slopeX(t);
      if (Math.abs(slope) < 1e-6) break;
      t -= error / slope;
    }
    let lo = 0, hi = 1;
    t = x;
    if (t < lo) return lo;
    if (t > hi) return hi;
    while (lo < hi) {
      const value = sampleX(t);
      if (Math.abs(value - x) < 1e-7) return t;
      if (x > value) lo = t; else hi = t;
      t = (hi - lo) / 2 + lo;
      if (hi - lo < 1e-7) break;
    }
    return t;
  };
  return x => (x <= 0 ? 0 : x >= 1 ? 1 : sampleY(solveX(x)));
}

export const linear = t => t;

const translate = (ty, sx = 1, sy = sx) => ({ transform: { ty, sx, sy } });

// App.svelte dampedSpring: the unit step response of a damped spring.
export function dampedSpring(t, zeta, omega) {
  const wd = omega * Math.sqrt(1 - zeta * zeta);
  const env = Math.exp(-zeta * omega * t);
  return env * (Math.cos(wd * t) + ((zeta * omega) / wd) * Math.sin(wd * t));
}

// The startup reveal's spring (App.svelte startupIconFrames, parity 18c):
// the response sampled at 77 offsets over 760 ms, played linearly between
// them as WAAPI does. The page writes each value with toFixed, so the
// samples are rounded the same way; scale(b) scaleX(x) scaleY(y) is b·x, b·y.
function startupIconFrames() {
  const steps = 76;
  const durationMs = 760;
  const frames = [];
  for (let i = 0; i <= steps; i++) {
    const p = i / steps;
    const resp = dampedSpring(p * (durationMs / 1000), 0.43, 18.5);
    const y = 18 * resp;
    const baseScale = 1 + (0.9 - 1) * resp;
    const stretch = 0.035 * resp;
    const scaleX = 1 + stretch;
    const scaleY = 1 - 0.72 * stretch;
    const base = Number(baseScale.toFixed(4));
    frames.push({
      at: p,
      opacity: p < 0.18 ? p / 0.18 : 1,
      transform: { ty: Number(y.toFixed(3)), sx: base * Number(scaleX.toFixed(4)), sy: base * Number(scaleY.toFixed(4)) },
    });
  }
  return frames;
}

// Keyframes verbatim from App.svelte (offsets as fractions).
export const ANIMATIONS = {
  'launch-bounce-a': {
    duration: 600, timing: linear, iterations: Infinity, fill: 'none',
    frames: [
      Object.assign({ at: 0, timing: cubicBezier(0, 0, 0.42, 1) }, translate(0)),
      Object.assign({ at: 0.5085, timing: cubicBezier(0.58, 0, 1, 1) }, translate(v => -v.rise)),
      Object.assign({ at: 1 }, translate(0)),
    ],
  },
  'launch-bounce-c': {
    duration: 940, timing: cubicBezier(0.3, 0, 0.3, 1), iterations: Infinity, fill: 'none',
    frames: [
      Object.assign({ at: 0 }, translate(0, 1, 1)),
      Object.assign({ at: 0.12 }, translate(0, 1.09, 0.9)),
      Object.assign({ at: 0.4 }, translate(v => v.size * -0.3, 0.93, 1.12)),
      Object.assign({ at: 0.62 }, translate(0, 1.1, 0.88)),
      Object.assign({ at: 0.78 }, translate(0, 0.98, 1.03)),
      Object.assign({ at: 1 }, translate(0, 1, 1)),
    ],
  },
  'launch-bounce-m': {
    duration: 1120, timing: linear, iterations: Infinity, fill: 'none',
    frames: [
      Object.assign({ at: 0, timing: cubicBezier(0.3, 0.68, 0.667, 1) }, translate(0)),
      Object.assign({ at: 0.44, timing: cubicBezier(0.333, 0, 0.667, 0.333) }, translate(v => v.size * -0.38)),
      Object.assign({ at: 0.86 }, translate(0)),
      Object.assign({ at: 1 }, translate(0)),
    ],
  },
  'icon-enter': {
    duration: 460, timing: linear, iterations: 1, fill: 'both',
    frames: [
      { at: 0, opacity: 0, blur: 10, transform: { ty: 22, sx: 0.42, sy: 0.42 } },
      { at: 0.22, opacity: 1, blur: 2, transform: { ty: 6, sx: 0.8, sy: 0.8 } },
      { at: 0.46, blur: 0, transform: { ty: -3, sx: 1.08, sy: 1.08 } },
      { at: 0.68, transform: { ty: 1, sx: 0.99, sy: 0.99 } },
      { at: 0.84, transform: { ty: 0, sx: 1.004, sy: 1.004 } },
      { at: 1, opacity: 1, blur: 0, transform: { ty: 0, sx: 1, sy: 1 } },
    ],
  },
  'icon-exit': {
    duration: 300, timing: cubicBezier(0.4, 0, 0.6, 1), iterations: 1, fill: 'both',
    frames: [
      { at: 0, opacity: 1, blur: 0, transform: { ty: 0, sx: 1, sy: 1 } },
      { at: 1, opacity: 0, blur: 8, transform: { ty: 20, sx: 0.3, sy: 0.3 } },
    ],
  },
  // Per tile with a delay of min(i, 100) · 22 ms; `both` holds frame 0
  // through the delay.
  'startup-icon': {
    duration: 760, timing: linear, iterations: 1, fill: 'both',
    frames: startupIconFrames(),
  },
  'pin-flash': {
    duration: 460, timing: cubicBezier(0.3, 0, 0.2, 1), iterations: 1, fill: 'none',
    frames: [
      { at: 0, transform: { ty: 0, sx: 1, sy: 1 } },
      { at: 0.3, transform: { ty: 0, sx: 1.28, sy: 1.28 } },
      { at: 0.62, transform: { ty: 0, sx: 0.94, sy: 0.94 } },
      { at: 1, transform: { ty: 0, sx: 1, sy: 1 } },
    ],
  },
};

// The underlying value of each property: what an animation without a fill
// shows once it ends.
const NEUTRAL = { opacity: 1, blur: 0, transform: { ty: 0, sx: 1, sy: 1 } };

function resolve(value, vars) {
  return typeof value === 'function' ? value(vars) : value;
}

function resolveProperty(name, value, vars) {
  if (name !== 'transform') return resolve(value, vars);
  return { ty: resolve(value.ty, vars), sx: resolve(value.sx, vars), sy: resolve(value.sy, vars) };
}

function mix(name, a, b, p) {
  if (name !== 'transform') return a + (b - a) * p;
  return { ty: a.ty + (b.ty - a.ty) * p, sx: a.sx + (b.sx - a.sx) * p, sy: a.sy + (b.sy - a.sy) * p };
}

// Iteration progress in [0, 1] at local time `time` (ms), or null once an
// animation without a fill has ended.
export function progressAt(animation, time) {
  const { duration, iterations } = animation;
  const t = Math.max(0, time);
  const active = duration * iterations;
  if (t >= active) return animation.fill === 'both' || animation.fill === 'forwards' ? 1 : null;
  return (t % duration) / duration;
}

// The property values of `name` at local time `time` (ms): { transform:
// { ty, sx, sy }, opacity, blur }, each present when the animation lists it.
// Null when the animation has ended without a fill.
export function sample(name, time, vars = {}) {
  const animation = ANIMATIONS[name];
  if (!animation) return null;
  const progress = progressAt(animation, time);
  if (progress === null) return null;
  const out = {};
  for (const property of Object.keys(NEUTRAL)) {
    // Each property's keyframes, filtered once per animation (the startup
    // spring has 77, sampled per tile per frame).
    const byProperty = animation.byProperty || (animation.byProperty = {});
    const frames = byProperty[property]
      || (byProperty[property] = animation.frames.filter(frame => frame[property] !== undefined));
    if (frames.length === 0) continue;
    let k = 0;
    while (k < frames.length - 2 && progress >= frames[k + 1].at) k++;
    const from = frames[k];
    const to = frames[Math.min(k + 1, frames.length - 1)];
    const span = to.at - from.at;
    const local = span > 0 ? Math.min(1, Math.max(0, (progress - from.at) / span)) : 1;
    const eased = (from.timing || animation.timing)(local);
    out[property] = mix(property, resolveProperty(property, from[property], vars),
      resolveProperty(property, to[property], vars), eased);
  }
  return out;
}

export function durationOf(name) {
  const animation = ANIMATIONS[name];
  return animation ? animation.duration : 0;
}

export function iterationsOf(name) {
  const animation = ANIMATIONS[name];
  return animation ? animation.iterations : 0;
}

// When a lingering infinite animation started at `start` lands: the first
// iteration boundary at or after `at`, the rest pose (App.svelte bounceLinger
// waits for animationiteration).
export function nextBoundary(name, start, at) {
  const duration = durationOf(name);
  if (duration <= 0) return at;
  return start + Math.ceil(Math.max(0, at - start) / duration) * duration;
}

// --- how high a launch hop reaches ---------------------------------------
// The launch animations, by name (TileSet picks the running one from the
// launch_animation setting).
export function launchNames() {
  return Object.keys(ANIMATIONS).filter(name => name.startsWith('launch-'));
}

// The highest the face's top edge reaches above its resting top during one
// iteration of `name` with live variables `vars` ({ rise, size }): a launch
// animation scales about the face's bottom centre, so the top sits at
// size·sy − ty above the bottom. Read from the keyframes themselves (every
// keyframe, plus 240 samples for a curve that overshoots between them), so
// adding or tuning an animation needs nothing else kept in sync.
export function peakOverflow(name, vars) {
  const animation = ANIMATIONS[name];
  if (!animation) return 0;
  const size = vars.size;
  const offsets = animation.frames.map(frame => frame.at);
  for (let i = 0; i <= 240; i++) offsets.push(i / 240);
  let peak = 0;
  for (const at of offsets) {
    const pose = sample(name, Math.min(at, 0.999999) * animation.duration, vars);
    if (!pose || !pose.transform) continue;
    peak = Math.max(peak, size * (pose.transform.sy - 1) - pose.transform.ty);
  }
  return peak;
}

// How far above a tile's resting BASE box a hop of any of `names` reaches at
// icon scale `scale`: the magnified face's own growth plus the hop. `rise`
// is the tile's live --bounce-rise at that scale (launchBounceRise).
export function hopAbove(names, base, scale, rise) {
  const vars = { rise: rise, size: base * scale };
  let peak = 0;
  for (const name of names) peak = Math.max(peak, peakOverflow(name, vars));
  return base * (scale - 1) + peak;
}
