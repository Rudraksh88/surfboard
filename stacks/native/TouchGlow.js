// The glass's touch glow, after iOS 26's (Apple Music's menus, measured frame
// by frame from a 30 fps screen recording, 2026-11-24). Pressed, a soft
// Gaussian of light comes up under the finger within ~100 ms and follows it;
// let go, it spreads out (its half-width ~2x within 67 ms, ~2.5x by 133 ms)
// as its peak fades as (1 + t/τ) e^(-t/τ), τ ≈ 83 ms, gone by ~430 ms: the
// ripple. Pure functions of the time since the press or release, so the
// motion can be driven by any clock and tested.
//
// Each returns { light, spread }: the light's share of its full strength and
// its radius in multiples of the held radius.

var pressTime = 0.09;       // s: the light comes up (ease-out)
var fadeTime = 0.083;       // s: τ of the release's fade
var spreadTime = 0.06;      // s: the spread's ease-out constant
var spreadGrowth = 1.6;     // it spreads to 1 + this times its held radius
var releaseTime = 0.6;      // s: gone (under 0.2% of the light left)

// `t` s into a press that began with `fromLight` left of the light (0 from
// rest; a press during a fade picks up its light). The light is under the
// pointer from the first frame: a press never starts spread out (picking up
// a faded glow's spread drew it across the glass, then narrowed it).
function press(t, fromLight) {
    var x = Math.max(0, Math.min(1, t / pressTime));
    var k = 1 - (1 - x) * (1 - x);
    return { light: fromLight + (1 - fromLight) * k, spread: 1 };
}

// `t` s after the pointer left a hover's light at `fromLight`: it fades as a
// release does, where it is. (Spreading out as a release does read as a
// click's ripple, or the light re-centring into the glass.)
function leave(t, fromLight) {
    return { light: release(t, fromLight).light, spread: 1 };
}

// `t` s after a release with the light at `fromLight`.
function release(t, fromLight) {
    var s = Math.max(0, t);
    var u = s / fadeTime;
    if (s >= releaseTime) return { light: 0, spread: 1 + spreadGrowth };
    return { light: fromLight * (1 + u) * Math.exp(-u),
             spread: 1 + spreadGrowth * (1 - Math.exp(-s / spreadTime)) };
}
