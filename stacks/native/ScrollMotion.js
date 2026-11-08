// Wheel and touchpad scrolling for the Grid and Settings (MomentumFlickable),
// after macOS. Pure functions over a small state object, driven by events
// (wheel(), at their own times) and by frames (frame(), at the current time),
// so tests can play recorded gestures through it.
//
// Bounds `b`: { lo, hi }, the scroll range in content px. Times in seconds on
// the events' clock (WheelClock).
//
// Touchpad (Wayland: ScrollBegin, pixel deltas about every 8 ms, ScrollEnd at
// the lift; no momentum of its own, no event while fingers rest):
// - Frames draw the fingers' path between their events' times, renderDelay in
//   the past, so the content moves evenly whatever the touchpad's and the
//   display's rates (events landing 0, 1 or 2 to a frame stuttered before).
// - Tracking accelerates as macOS's does: drags move the content about twice
//   as far as the fingers, flicks more the faster they are (gain()), through
//   a slight lag that evens out the touchpad's uneven deltas.
// - After the fingers' last movement the content carries straight on at its
//   own speed, decaying (momentum), so a flick leaves without a hitch or a
//   change of speed while the touchpad has yet to report the lift. No lift
//   within restDelay means fingers resting: the motion brakes to a stop.
// - Momentum running when fingers land keeps going under them (flicks add up),
//   until they move against it (it brakes within a few frames), hold still,
//   or move much slower than it.
// - Past an end the content follows the fingers ever less (a rubber band) and
//   springs back on release; momentum into an end bounces past it and back.
// Wheel: a notch eases the content a few lines; notches pushing past an end
// stretch a band that springs back once they stop.

// Touchpad.
var renderDelay = 0.012;      // s: frames show the path this far back (over an event interval)
// Tracking gain for the fingers' speed s (px/s): 1 + (s / gainSpeed)^gainPower,
// plus the drag term below, at most maxGain. Played through recorded gestures
// (2026-11-08): drags move about 2.1 times as far as 1:1, a normal flick about
// 2.4 times while touching, and normal flicks travel about 1.45 times
// release 127's.
var gainSpeed = 4500;
var gainPower = 0.8;
var maxGain = 3;
// Drags (fingers moving at a few hundred to a couple of thousand px/s) gain
// dragGain (1 - e^(-s / dragSpeed)) e^(-(s / dragFade)^2) more, gone by flick
// speeds; the content's speed still rises with the fingers'.
var dragGain = 1.4;
var dragSpeed = 300;
var dragFade = 2000;
var speedSmoothing = 0.03;    // s: the speed the gain reads is smoothed over about this long
// The content follows the path through a first-order lag this long: a
// touchpad's deltas are uneven event to event (27 px, then 49, then 31 at one
// speed), which the gain would magnify into a shaky scroll.
var trackSmoothing = 0.008;
var velocityWindow = 0.01;    // s: the path's speed at its last movement, over this long
var flingDecay = 0.28;        // s: momentum's time constant
var restDelay = 0.07;         // s after the last movement with no lift (seen up to 65 ms): fingers resting
// Fingers that were slowing down (under half their speed of the last
// stopWindow) are stopping, not flicking: they count as resting sooner and
// brake faster.
var stopDelay = 0.012;
var stopDecay = 0.02;
var stopWindow = 0.06;
var holdDecay = 0.035;        // s: momentum held by resting or slow fingers, or an end, brakes this fast
var reverseDecay = 0.015;     // s: momentum against the fingers brakes this fast
var catchGrace = 0.06;        // s into a touch before slow fingers hold the momentum
var catchRatio = 0.3;         // fingers slower than this share of the momentum hold it
var maxFling = 16000;         // px/s
var stopSpeed = 8;            // px/s: momentum ends below this
// Bands and the bounce.
var rubberStiffness = 0.55;   // x px past an end shows as L (1 - 1 / (1 + c x / L))
var touchBandLimit = 130;     // L for fingers
var wheelBandLimit = 120;     // L for notches
var bounceSpring = 20;        // /s: the spring back from past an end (critically damped)
var maxBounceSpeed = 2000;    // px/s: speed carried past an end
// Wheel.
var wheelLine = 24;           // px per wheel line, as Qt's Flickable
var wheelSpring = 24;         // /s: a notch eases in (critically damped)
var wheelStretch = 0.4;       // px of band per px a notch pushes past an end
var wheelRelease = 0.15;      // s without notches before a stretched band springs back
var maxStep = 1 / 240;        // s: spring integration substep

// Qt::ScrollPhase.
var noScrollPhase = 0, scrollBegin = 1, scrollUpdate = 2, scrollEnd = 3;

function create(y) {
    return { y: y, v: 0, mode: "idle", r: null, target: y, band: 0, since: 0, thrown: null };
}

// Stop wherever `y` is: a programmatic scroll, or syncing to one made outside.
function jump(s, y) {
    s.y = y; s.v = 0; s.mode = "idle"; s.target = y; s.band = 0;
    return s;
}

function moving(s) {
    return s.mode !== "idle";
}

// Where a wheel step or a glide is heading; otherwise the position.
function goal(s) {
    return s.mode === "wheel" ? s.target : s.y;
}

function clamp(y, b) {
    return Math.max(b.lo, Math.min(b.hi, y));
}

function rubber(x, d) {
    return d * (1 - 1 / (1 + rubberStiffness * x / d));
}

function unrubber(r, d) {
    r = Math.min(r, d * 0.999);
    return d * (1 / (1 - r / d) - 1) / rubberStiffness;
}

// The content position shown for an unconstrained position p, and back.
function banded(p, b) {
    if (p < b.lo) return b.lo - rubber(b.lo - p, touchBandLimit);
    if (p > b.hi) return b.hi + rubber(p - b.hi, touchBandLimit);
    return p;
}

function unbanded(y, b) {
    if (y < b.lo) return b.lo - unrubber(b.lo - y, touchBandLimit);
    if (y > b.hi) return b.hi + unrubber(y - b.hi, touchBandLimit);
    return y;
}

// The tracking gain at the fingers' speed (px/s).
function gain(speed) {
    var v = Math.max(0, speed);
    var drag = dragGain * (1 - Math.exp(-v / dragSpeed)) * Math.exp(-(v / dragFade) * (v / dragFade));
    return Math.min(maxGain, 1 + Math.pow(v / gainSpeed, gainPower) + drag);
}

// A speed v0 from t0, decaying with flingDecay until tb and then with `fast`
// (holdDecay unless given): at time x, { v, d } (speed, distance since t0).
function decayed(v0, t0, tb, x, fast) {
    var u = Math.max(0, Math.min(x, tb) - t0), e = Math.exp(-u / flingDecay);
    var v = v0 * e, d = v0 * flingDecay * (1 - e);
    if (x > tb) {
        var k = fast || holdDecay, f = Math.exp(-(x - Math.max(tb, t0)) / k);
        d += v * k * (1 - f);
        v *= f;
    }
    return { v: v, d: d };
}

// Momentum after the lift: the fingers' path carried on, decaying, through
// the tracking lag, in closed form from the release (input at cx with speed
// cv, content at cx + cc behind it): the same motion whenever a frame
// releases it. At x, { y, v }.
function coastAt(s, x) {
    var u = Math.max(0, x - s.ta), e = Math.exp(-u / flingDecay);
    var k = flingDecay * flingDecay / (flingDecay - trackSmoothing);
    var input = s.cx + s.cv * flingDecay * (1 - e);
    var y = s.cx + s.cv * flingDecay - s.cv * k * e + s.cc * Math.exp(-u / trackSmoothing);
    return { y: y, v: (input - y) / trackSmoothing };
}

// ---------------------------------------------------------------- touchpad

// The path's value at x, from its points [t, F], linear between them.
function pathAt(pts, x) {
    var n = pts.length;
    if (x >= pts[n - 1][0]) return pts[n - 1][1];
    if (x <= pts[0][0]) return pts[0][1];
    var i = n - 1;
    while (i > 0 && pts[i - 1][0] > x) i--;
    var a = pts[i - 1], c = pts[i];
    return a[1] + (c[1] - a[1]) * (x - a[0]) / (c[0] - a[0]);
}

// The path's speed over velocityWindow up to its last point.
function pathSpeed(pts) {
    var n = pts.length, last = pts[n - 1];
    var x = Math.max(pts[0][0], last[0] - velocityWindow);
    return last[0] - x < 1e-4 ? 0 : (last[1] - pathAt(pts, x)) / (last[0] - x);
}

// When the fingers' momentum after their last movement starts braking: at
// restDelay unless the lift came first, or once the content left the range.
function restAt(s) {
    var delay = s.stopping ? stopDelay : restDelay;
    // (A lift handled late, its frames already braking, keeps the brake.)
    var t = s.ended && s.tEnd <= s.last + delay && !s.braked ? Infinity : s.last + delay;
    return Math.min(t, s.held);
}

// The content (unconstrained) and its speed at x while touching.
function touchAt(s, x) {
    var F, vF, n = s.pts.length;
    if (n < 2) {
        F = 0; vF = 0;
    } else if (x <= s.last) {
        F = pathAt(s.pts, x);
        var i = n - 1;
        while (i > 1 && s.pts[i - 1][0] > x) i--;
        var a = s.pts[i - 1], c = s.pts[i];
        vF = (c[1] - a[1]) / Math.max(c[0] - a[0], 1e-4);
    } else {
        var e = decayed(s.vf, s.last, restAt(s), x, s.stopping ? stopDecay : 0);
        F = s.pts[n - 1][1] + e.d;
        vF = e.v;
    }
    var carry = decayed(s.carry, s.t0, Math.min(s.carryHeld, restAt(s)), x, s.carryFast);
    return { raw: s.anchor + F + carry.d, v: vF + carry.v, carry: carry.v };
}

// Fingers land at render time r: the content is picked up where it shows,
// and momentum running keeps going under them.
function beginTouch(s, b, r) {
    var raw = unbanded(s.y, b), carry = 0;
    if (s.mode === "coast") {
        var c = coastAt(s, r);
        raw = c.y; carry = c.v;
    } else if (s.mode === "touch") {
        raw = s.fy; carry = s.v;
    }
    s.mode = "touch";
    s.ended = false; s.tEnd = 0;
    // The smoothing starts settled at the carried speed: its input runs that
    // speed's lag ahead of the content.
    s.anchor = raw + carry * trackSmoothing;
    s.fy = raw;
    s.fx = s.anchor;
    s.fr = r;
    s.t0 = r;
    s.pts = [[r, 0]];
    s.events = 0;
    s.speed = 0;
    s.last = r;
    s.vf = 0;
    s.stopping = false;
    s.braked = false;
    s.shift = 0;                  // added to the events' times (late handling)
    s.lastEvent = r;
    s.held = Infinity;            // the fingers' momentum brakes from here
    s.carry = carry;
    s.carryHeld = Infinity;       // the carried momentum brakes from here
    s.carryFast = 0;
    s.band = 0;
}

function holdCarry(s, t, fast) {
    if (t < s.carryHeld) { s.carryHeld = Math.max(t, s.r); s.carryFast = fast || 0; }
}

// One movement of d px (content direction) at time t.
function track(s, t, d) {
    var n = s.pts.length, last = s.pts[n - 1];
    // The frames have run past the last movement (an event later than the
    // render delay): continue from what they showed.
    if (s.r > last[0]) {
        last = [s.r, last[1] + decayed(s.vf, s.last, restAt(s), s.r, s.stopping ? stopDecay : 0).d];
        s.pts.push(last);
    }
    // Speeds come from the events' own spacing. Events handled later than
    // the render delay (a busy GUI thread) would fall before frames already
    // drawn: the gesture's times shift later, spacing kept.
    var interval = s.events ? t - s.lastEvent : 0.008;
    s.lastEvent = t;
    t += s.shift;
    if (t <= last[0]) {
        var late = last[0] - t + Math.min(Math.max(interval, 0.001), 0.016);
        s.shift += late;
        t += late;
    }
    var speed = Math.abs(d) / Math.max(interval, 0.003);
    s.speed = s.events ? s.speed + (speed - s.speed) * (1 - Math.exp(-interval / speedSmoothing)) : speed;
    // No faster than momentum may leave, so it leaves at the content's speed.
    var g = Math.max(1, Math.min(gain(s.speed), maxFling / Math.max(speed, 1)));
    s.pts.push([t, last[1] + g * d]);
    if (s.pts.length > 32) s.pts.shift();
    s.last = t;
    s.events++;
    s.held = Infinity;
    s.braked = false;
    s.vf = pathSpeed(s.pts);
    var peak = 0;
    for (var i = s.pts.length - 1; i > 0 && t - s.pts[i][0] < stopWindow; i--)
        peak = Math.max(peak, Math.abs((s.pts[i][1] - s.pts[i - 1][1]) / (s.pts[i][0] - s.pts[i - 1][0])));
    s.stopping = Math.abs(s.vf) < 0.5 * peak;
    if (s.carry !== 0 && s.carryHeld === Infinity) {
        if (s.carry * d < 0 && Math.abs(d) >= 1) {
            holdCarry(s, t, reverseDecay);
        } else if (t - s.t0 > catchGrace) {
            var carry = decayed(s.carry, s.t0, Infinity, t).v;
            if (s.vf * carry < catchRatio * carry * carry) holdCarry(s, t);
        }
    }
}

// The lift seen and the frames past the last movement: momentum takes over,
// continuing the path and the content exactly.
function release(s, b, p) {
    var v = Math.max(-maxFling, Math.min(maxFling, s.v));
    var input = Math.max(-maxFling, Math.min(maxFling, p.v));
    s.thrown = { lift: s.vf, gap: s.tEnd - s.last, carry: p.carry, v: v };
    var y = banded(s.fy, b);
    s.y = y;
    if (y < b.lo || y > b.hi) {
        s.mode = "spring"; s.target = clamp(y, b); s.band = 0;
        s.v = Math.max(-maxBounceSpeed, Math.min(maxBounceSpeed, v));
    } else if (Math.abs(v) > stopSpeed || Math.abs(input) > stopSpeed) {
        var k = flingDecay * flingDecay / (flingDecay - trackSmoothing);
        s.mode = "coast"; s.ta = s.r; s.cx = s.fx; s.cv = input;
        s.cc = s.fy - s.fx - input * flingDecay + input * k;
        s.v = v;
    } else {
        s.mode = "idle"; s.v = 0; s.target = y;
    }
}

// ---------------------------------------------------------------- events

// One wheel event: { phase (Qt::ScrollPhase), pixel, angle (Qt's signs:
// positive scrolls towards the top), lines per notch } at time t, handled at
// time now (both on the event clock).
function wheel(s, e, b, t, now) {
    var pixel = e.pixel || 0, angle = e.angle || 0;
    var r = now - renderDelay;
    if (s.r === null || s.mode === "idle") s.r = r;
    r = Math.max(r, s.r);
    if (e.phase === scrollBegin) {
        // Qt Wayland starts each gesture with two ScrollBegins.
        if (s.mode !== "touch" || s.ended) beginTouch(s, b, r);
    } else if (e.phase === scrollEnd) {
        if (s.mode === "touch" && !s.ended) { s.ended = true; s.tEnd = Math.max(t + s.shift, s.last); }
    } else if (pixel !== 0 && e.phase === scrollUpdate) {
        if (s.mode !== "touch" || s.ended) beginTouch(s, b, r);
        track(s, t, -pixel);
    } else if (pixel !== 0) {
        // Pixel deltas without phases: no release will come, so no band.
        jump(s, clamp(s.y - pixel, b));
    } else if (angle !== 0 && e.phase === noScrollPhase) {
        var base = s.mode === "wheel" ? s.target : clamp(s.y, b);
        // A notch stops momentum and fingers; a settling spring keeps its speed.
        if (s.mode !== "wheel" && s.mode !== "spring") { s.v = 0; s.band = 0; }
        var delta = -angle / 120 * (e.lines || 3) * wheelLine;
        s.target = clamp(base + delta, b);
        var excess = base + delta - s.target;
        // Past an end the notches stretch a band, as far as they push
        // (turning back into the content lets it go).
        if (excess !== 0 && excess * s.band >= 0) s.band += excess;
        else if (delta * s.band < 0) s.band = 0;
        s.since = 0;
        s.mode = "wheel";
    }
    return s;
}

// Ease to `y` (clamped) as a notch does: keys, revealing a control.
function glide(s, y, b, now) {
    if (s.mode === "idle" || s.r === null) s.r = now - renderDelay;
    if (s.mode !== "wheel" && s.mode !== "spring") s.v = 0;
    s.band = 0;
    s.since = 0;
    s.target = clamp(y, b);
    s.mode = "wheel";
    return s;
}

// ---------------------------------------------------------------- frames

// The content at the current time `now`: sets s.y (and s.v).
function frame(s, b, now) {
    var r = now - renderDelay;
    if (s.r === null) s.r = r;
    var dt = Math.min(Math.max(0, r - s.r), 0.05);
    s.r = r = Math.max(r, s.r);
    if (s.mode === "touch") {
        if (!s.ended && r > restAt(s)) s.braked = true;
        var p = touchAt(s, r);
        // Past an end the fingers hold the band: momentum brakes.
        if ((s.fy < b.lo || s.fy > b.hi) && s.held === Infinity) {
            s.held = Math.max(r, s.last);
            holdCarry(s, r);
            p = touchAt(s, r);
        }
        // The lag's exact response to the path, taken as linear since the
        // last frame.
        var h = r - s.fr;
        if (h > 0) {
            var k = (p.raw - s.fx) / h, lag = k * trackSmoothing;
            s.fy = p.raw - lag + (s.fy - s.fx + lag) * Math.exp(-h / trackSmoothing);
            s.fx = p.raw;
            s.fr = r;
        }
        s.y = banded(s.fy, b);
        s.v = (s.fx - s.fy) / trackSmoothing;
        // A lift lost on the way: fingers long still count as lifted.
        if (!s.ended && r - s.last > 3) { s.ended = true; s.tEnd = r; }
        if (s.ended && r >= s.last) release(s, b, p);
        return s;
    }
    if (s.mode === "coast") {
        var c = coastAt(s, r);
        s.y = c.y; s.v = c.v;
        if (s.y < b.lo || s.y > b.hi) {
            s.mode = "spring"; s.target = clamp(s.y, b); s.band = 0;
            s.v = Math.max(-maxBounceSpeed, Math.min(maxBounceSpeed, s.v));
        } else if (Math.abs(s.v) < stopSpeed) {
            s.mode = "idle"; s.v = 0; s.target = s.y;
        }
        return s;
    }
    // Notches, glides and the spring back: critically damped springs towards
    // the target, which always lies within the range, stepped exactly. A
    // notch's stretched band holds the content past the end until the
    // notches stop, then lets it spring back.
    var remaining = dt;
    while (remaining > 0 && (s.mode === "wheel" || s.mode === "spring")) {
        var h = Math.min(maxStep, remaining);
        remaining -= h;
        s.target = clamp(s.target, b);
        if (s.band !== 0) {
            s.since += h;
            if (s.since > wheelRelease) { s.band = 0; s.mode = "spring"; }
        }
        var aim = s.target + (s.band > 0 ? 1 : -1) * rubber(Math.abs(s.band) * wheelStretch, wheelBandLimit);
        var w = s.mode === "wheel" ? wheelSpring : bounceSpring;
        var x = s.y - aim, c = s.v + w * x, decay = Math.exp(-w * h);
        s.y = aim + (x + c * h) * decay;
        s.v = (s.v - w * c * h) * decay;
        if (s.band === 0 && Math.abs(s.y - s.target) < 0.05 && Math.abs(s.v) < 2) {
            s.y = s.target; s.v = 0; s.mode = "idle";
        }
    }
    return s;
}
