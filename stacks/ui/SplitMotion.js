// Spring physics for the Grid header's pill splitting into a folder button and
// a search field, and merging back. Pure functions over a small state object,
// so the motion can be stepped by a frame clock or by tests.
//
// Geometry `g`: { width, pill, size, field } in logical px. At rest closed,
// the folder capsule lies inside the pill (union = pill); at rest open, it
// sits at x 0 and the field fills the right `field` px.
//
// Goo: the capsules themselves only ever combine as a plain union (a smooth
// union would bulge where their top and bottom edges coincide while they
// overlap). A neck joins them instead: two tapered halves, each from a
// capsule's cap centre towards the midpoint, thick at the capsule and thinner
// where they meet. While the capsules overlap both halves are full height
// with no smoothing, so the outline is crease-free, as surface tension would
// make it. As they part the neck narrows into a waist, smoothed into each
// capsule; the folder's overshoot stretches it and the waist pinches to a
// hair before it parts, so the break is continuous. The halves then retract
// into their capsules as points and the snap kicks a jelly wobble. Closing
// runs the other way: the points reach out, touch and thicken into the pill.

var folderSpring = { stiffness: 200, damping: 18 };   // opening: ~7% overshoot, then settle
// Closing, the folder glides home without overshoot: its glyph rides the
// capsule and would run into the search glyph. The pill still bounces.
var folderCloseSpring = { stiffness: 200, damping: 26 };
var fieldSpring = { stiffness: 260, damping: 24 };
var neckSpring = { stiffness: 400, damping: 40 };
var pinchSpring = { stiffness: 900, damping: 60 };     // the waist thinning to a hair (~130 ms)
var retractSpring = { stiffness: 260, damping: 26 };  // halves pulling back after the snap
var reachSpring = { stiffness: 1600, damping: 80 };   // halves reaching out to merge (~100 ms)
var wobbleSpring = { stiffness: 420, damping: 9 };    // lightly damped jelly
// Neck thickness at the capsules as a share of their height: full while they
// overlap, this much once stretched. The waist narrows further, to this
// share of that at the snap gap, before pinching off.
var neckHeightStretched = 0.56;
var waistStretched = 0.4;
// Smooth-union radius of the stretched neck; none while the capsules overlap,
// where the full-height neck's edges run along theirs.
var neckBlend = 12;
var snapGap = 18;             // the stretched neck pinches off past this gap
var settleGap = 2;            // ...or once the folder slows with any gap
var mergeGap = 12;            // closing: the halves reach out below this gap
var pinched = 0.9;            // pinch at which the hair-thin waist parts
// Retracted, a half's tip rests this far out from its cap centre (as a share
// of the cap radius): just inside the capsule, so reaching out shows from the
// first frame and retracting ends out of sight.
var tipRest = 0.7;
var snapKick = 12;            // wobble velocity from a snap
var stretchPerSpeed = 1 / 2600;
var maxStretch = 0.16;
var wobbleSquash = 0.1;
var fieldRecoil = 5;          // px the field's end gives with the wobble
var maxStep = 1 / 240;        // integration substep (s)

function smoothstep(a, b, x) {
    var t = Math.max(0, Math.min(1, (x - a) / (b - a)));
    return t * t * (3 - 2 * t);
}

function targets(open, g) {
    return open ? { folder: 0, field: g.width - g.field }
                : { folder: g.width - g.pill, field: g.width - g.pill };
}

// Rest: closed, a full neck that collapses onto the folder capsule and draws
// nothing; open, parted and retracted.
function create(open, g) {
    var t = targets(open, g);
    return { folder: t.folder, folderV: 0, field: t.field, fieldV: 0,
             neck: open ? 0 : 1, neckV: 0, pinch: open ? 1 : 0, pinchV: 0,
             reach: open ? 0 : 1, reachV: 0, wobble: 0, wobbleV: 0, snapped: open, pinching: false, snaps: 0 };
}

function gapOf(s, g) {
    return s.field - (s.folder + g.size);
}

// How much neck the gap supports while joined: full while they overlap,
// thinning as they part.
function neckTarget(gap) {
    return 1 - smoothstep(-4, 26, gap);
}

function spring(x, v, target, spec, dt) {
    var a = -spec.stiffness * (x - target) - spec.damping * v;
    v += a * dt;
    return [x + v * dt, v];
}

function step(s, dt, open, g) {
    var t = targets(open, g);
    var remaining = Math.max(0, dt);
    while (remaining > 0) {
        var h = Math.min(maxStep, remaining);
        remaining -= h;
        var r = spring(s.folder, s.folderV, t.folder, open ? folderSpring : folderCloseSpring, h);
        s.folder = r[0]; s.folderV = r[1];
        r = spring(s.field, s.fieldV, t.field, fieldSpring, h);
        s.field = r[0]; s.fieldV = r[1];
        var gap = gapOf(s, g);
        if (s.snapped && !open && gap < mergeGap) s.snapped = false;
        // Opening, a pinch that has started runs to the break even if the
        // folder's bounce narrows the gap again; closing cancels it.
        if (!open) s.pinching = false;
        else if (!s.snapped && (gap > snapGap || (gap > settleGap && Math.abs(s.folderV) < 30))) s.pinching = true;
        var pinchTarget, neckGoal, reachGoal, neckSpec, reachSpec;
        if (s.snapped) {
            pinchTarget = 1; neckGoal = 0; reachGoal = 0;
            neckSpec = retractSpring; reachSpec = retractSpring;
        } else {
            // Opening, the waist pinches once stretched far enough (or once the
            // folder settles apart); closing, it joins once the halves touch.
            pinchTarget = open ? (s.pinching ? 1 : 0) : (s.reach > 0.9 ? 0 : 1);
            neckGoal = neckTarget(gap); reachGoal = 1;
            neckSpec = neckSpring; reachSpec = reachSpring;
        }
        r = spring(s.pinch, s.pinchV, pinchTarget, pinchSpring, h);
        s.pinch = Math.max(0, Math.min(1, r[0])); s.pinchV = r[1];
        r = spring(s.neck, s.neckV, neckGoal, neckSpec, h);
        s.neck = Math.max(0, r[0]); s.neckV = r[1];
        r = spring(s.reach, s.reachV, reachGoal, reachSpec, h);
        s.reach = Math.max(0, Math.min(1, r[0])); s.reachV = r[1];
        if (!s.snapped && open && s.pinch > pinched) {
            s.snapped = true;
            s.pinching = false;
            s.snaps++;
            s.wobbleV += snapKick;
        }
        r = spring(s.wobble, s.wobbleV, 0, wobbleSpring, h);
        s.wobble = r[0]; s.wobbleV = r[1];
    }
    return s;
}

function atRest(s, open, g) {
    var t = targets(open, g);
    var rest = create(open, g);
    return Math.abs(s.folder - t.folder) < 0.02 && Math.abs(s.folderV) < 0.5
        && Math.abs(s.field - t.field) < 0.02 && Math.abs(s.fieldV) < 0.5
        && Math.abs(s.neck - rest.neck) < 0.002 && Math.abs(s.neckV) < 0.05
        && Math.abs(s.pinch - rest.pinch) < 0.002 && Math.abs(s.reach - rest.reach) < 0.002
        && Math.abs(s.wobble) < 0.001 && Math.abs(s.wobbleV) < 0.02;
}

// Settle exactly on the targets (called once at rest, so resting shapes land
// on whole pixels).
function settle(s, open, g) {
    var fresh = create(open, g);
    for (var key in fresh) if (key !== "snaps") s[key] = fresh[key];
    return s;
}

function rect(x, y, w, h) { return { x: x, y: y, width: w, height: h }; }
// A neck half: from `base` (a capsule's cap centre) to `tip`, radii at each
// end, on the capsules' centre line. Zero radii: absent.
function half(base, tip, baseRadius, tipRadius) {
    return { base: base, tip: tip, baseRadius: baseRadius, tipRadius: tipRadius };
}
var noHalf = half(0, 0, 0, 0);

// Capsules, neck halves and blend for GlassBlob, plus the folder glyph's
// squash and the opening progress (0 closed .. 1 open, beyond on overshoot).
function shapes(s, g) {
    var gap = gapOf(s, g);
    // The folder stretches along its flight only once it has left the pill;
    // inside, a shorter capsule would leave a step in the outline.
    var stretch = Math.min(maxStretch, Math.abs(s.folderV) * stretchPerSpeed) * smoothstep(-6, 6, gap);
    var sx = (1 + stretch) * (1 + wobbleSquash * s.wobble);
    var sy = (1 - stretch * 0.5) * (1 - wobbleSquash * s.wobble);
    var fw = g.size * sx, fh = g.size * sy;
    var folder = rect(s.folder + (g.size - fw) / 2, (g.size - fh) / 2, fw, fh);
    var fieldX = s.field + fieldRecoil * s.wobble;
    var field = rect(fieldX, 0, g.width - fieldX, g.size);
    var neckLeft = noHalf, neckRight = noHalf, blend = 0;
    // Between the facing cap centres. (The folder is a circle while the
    // capsules overlap, where its stretch is off.)
    var from = folder.x + folder.width - folder.height / 2;
    var to = field.x + field.height / 2;
    // Overlapping, the neck is exactly full height even while its spring is
    // still arriving; apart, its spring sets it.
    var amount = Math.max(s.neck, 1 - smoothstep(-24, -2, gap));
    var baseRadius = Math.min(folder.height, field.height) / 2
        * (1 - (1 - neckHeightStretched) * smoothstep(-6, 14, gap)) * amount;
    // The waist narrows further than the ends and pinches to nothing; while
    // the capsules overlap it stays full, so no crease shows as they merge.
    var waistOpen = Math.max(1 - s.pinch, 1 - smoothstep(-24, -2, gap));
    var waistRadius = baseRadius * (1 - (1 - waistStretched) * smoothstep(-6, snapGap, gap)) * waistOpen;
    if (baseRadius > 0.125 && to > from) {
        var mid = (from + to) / 2;
        var leftRest = Math.min(tipRest * folder.height / 2, mid - from);
        var rightRest = Math.min(tipRest * field.height / 2, to - mid);
        blend = neckBlend * s.neck * smoothstep(-6, 8, gap);
        neckLeft = half(from, from + leftRest + (mid - from - leftRest) * s.reach, baseRadius, waistRadius);
        neckRight = half(to, to - rightRest - (to - mid - rightRest) * s.reach, baseRadius, waistRadius);
    }
    var closedX = g.width - g.pill;
    return {
        folder: folder, field: field, neckLeft: neckLeft, neckRight: neckRight,
        neckY: g.size / 2, blend: blend,
        folderScaleX: sx, folderScaleY: sy,
        progress: closedX > 0 ? (closedX - s.folder) / closedX : 1
    };
}
