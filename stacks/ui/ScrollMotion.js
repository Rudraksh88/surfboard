// Wheel and touchpad scrolling for the Grid, with a rubber band and a bounce
// at both ends. Pure functions over a small state object, so the motion can be
// stepped by a frame clock or by tests.
//
// Bounds `b`: { lo, hi }, the scroll range in content px.
//
// A touchpad (Wayland sends ScrollBegin, pixel deltas, ScrollEnd and no
// momentum of its own) moves the content with the fingers; past an end it
// follows ever less, like a rubber band. On release it springs back from past
// an end, or carries on with momentum that decays and, running into an end,
// overshoots it and springs back. A mouse wheel eases the content a few lines
// per notch; notches pushing past an end stretch a rubber band too, which
// springs back once they stop. Both bands tighten gradually towards a limit.

var wheelLine = 24;           // px per wheel line, as Qt's Flickable
var wheelSpring = 24;         // /s: a wheel step eases in (critically damped)
var bounceSpring = 20;        // /s: the spring back from past an end
var rubberStiffness = 0.55;   // x px past an end shows as L (1 - 1 / (1 + c x / L))
// The limits L the bands tighten towards: the first px pulled past an end
// show at the same rate (c), each further one less.
var touchBandLimit = 130;
var wheelBandLimit = 120;
var flingDecay = 0.4;         // s: momentum's time constant
var minFling = 150;           // px/s: slower releases just stop
var stopSpeed = 20;           // px/s: momentum ends below this
var maxBounceSpeed = 2000;    // px/s: speed carried past an end
var wheelStretch = 0.4;       // px of rubber band pulled per px a notch pushes past an end
var wheelRelease = 0.15;      // s without notches before a stretched band springs back
// The release speed: the movement over this long before the touchpad reports
// the fingers lifted, over that whole time (as GTK's kinetic scrolling), so a
// short pause while lifting softens the speed instead of losing it.
var sampleWindow = 0.15;
var maxStep = 1 / 240;        // integration substep (s)

// Qt::ScrollPhase.
var noScrollPhase = 0, scrollBegin = 1, scrollUpdate = 2, scrollEnd = 3;

function create(y) {
    return { y: y, v: 0, target: y, mode: "idle", raw: y, samples: [], band: 0, since: 0 };
}

// Stop wherever `y` is: a programmatic scroll, or syncing to one made outside.
function jump(s, y) {
    s.y = y; s.v = 0; s.target = y; s.raw = y; s.mode = "idle"; s.samples = []; s.band = 0;
    return s;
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

// The content position shown for an unconstrained finger position p, and back.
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

function moving(s) {
    return s.mode === "wheel" || s.mode === "fling" || s.mode === "spring";
}

function beginTouch(s, b) {
    s.mode = "touch";
    s.raw = unbanded(s.y, b);
    s.v = 0;
    s.samples = [];
    s.band = 0;
}

// The content's speed over the last moments of a touchpad scroll (px/s),
// ending at the release.
function releaseSpeed(s, now) {
    var recent = s.samples.filter(function (sample) { return now - sample[0] <= sampleWindow; });
    if (!recent.length) return 0;
    var span = Math.max(now - recent[0][0], 1 / 120);
    var distance = 0;
    for (var i = 0; i < recent.length; i++) distance += recent[i][1];
    return distance / span;
}

function release(s, b, now) {
    var v = releaseSpeed(s, now);
    s.samples = [];
    if (s.y < b.lo || s.y > b.hi) {
        s.mode = "spring"; s.target = clamp(s.y, b);
        s.v = Math.max(-maxBounceSpeed, Math.min(maxBounceSpeed, v));
    } else if (Math.abs(v) > minFling) {
        s.mode = "fling"; s.v = v;
    } else {
        s.mode = "idle"; s.v = 0; s.target = s.y;
    }
}

// One wheel event: { phase (Qt::ScrollPhase), pixel, angle (Qt's signs:
// positive scrolls towards the top), lines per notch }. `now` in seconds.
function wheel(s, e, b, now) {
    var pixel = e.pixel || 0, angle = e.angle || 0;
    if (e.phase === scrollBegin) {
        beginTouch(s, b);
    } else if (e.phase === scrollEnd) {
        if (s.mode === "touch") release(s, b, now);
    } else if (pixel !== 0 && e.phase === scrollUpdate) {
        if (s.mode !== "touch") beginTouch(s, b);
        var before = s.y;
        s.raw -= pixel;
        s.y = banded(s.raw, b);
        s.samples.push([now, s.y - before]);
        while (s.samples.length && now - s.samples[0][0] > sampleWindow) s.samples.shift();
    } else if (pixel !== 0) {
        // Pixel deltas without phases: no release will come, so no rubber band.
        jump(s, clamp(s.y - pixel, b));
    } else if (angle !== 0 && e.phase === noScrollPhase) {
        var base = s.mode === "wheel" ? s.target : clamp(s.y, b);
        // A notch stops momentum; a settling spring keeps its speed.
        if (s.mode !== "wheel" && s.mode !== "spring") { s.v = 0; s.band = 0; }
        var delta = -angle / 120 * (e.lines || 3) * wheelLine;
        s.target = clamp(base + delta, b);
        var excess = base + delta - s.target;
        // Past an end the notches stretch a rubber band, as far as they push
        // (turning back into the content lets it go).
        if (excess !== 0 && excess * s.band >= 0) s.band += excess;
        else if (delta * s.band < 0) s.band = 0;
        s.since = 0;
        s.mode = "wheel";
    }
    return s;
}

function step(s, dt, b) {
    var remaining = Math.max(0, dt);
    while (remaining > 0 && moving(s)) {
        var h = Math.min(maxStep, remaining);
        remaining -= h;
        if (s.mode === "fling") {
            s.v *= Math.exp(-h / flingDecay);
            s.y += s.v * h;
            if (s.y < b.lo || s.y > b.hi) {
                s.mode = "spring";
                s.target = clamp(s.y, b);
                s.v = Math.max(-maxBounceSpeed, Math.min(maxBounceSpeed, s.v));
            } else if (Math.abs(s.v) < stopSpeed) {
                s.mode = "idle"; s.v = 0; s.target = s.y;
            }
            continue;
        }
        // Wheel steps and the spring back: critically damped springs towards
        // the target, which always lies within the bounds, stepped exactly. A
        // wheel's stretched band holds the content past the end until the
        // notches stop, then lets it spring back as a touchpad's would.
        s.target = clamp(s.target, b);
        if (s.band !== 0) {
            s.since += h;
            if (s.since > wheelRelease) { s.band = 0; s.mode = "spring"; }
        }
        var goal = s.target + (s.band > 0 ? 1 : -1) * rubber(Math.abs(s.band) * wheelStretch, wheelBandLimit);
        var w = s.mode === "wheel" ? wheelSpring : bounceSpring;
        var x = s.y - goal, c = s.v + w * x, decay = Math.exp(-w * h);
        s.y = goal + (x + c * h) * decay;
        s.v = (s.v - w * c * h) * decay;
        if (s.band === 0 && Math.abs(s.y - s.target) < 0.05 && Math.abs(s.v) < 2) {
            s.y = s.target; s.v = 0; s.mode = "idle";
        }
    }
    return s;
}
