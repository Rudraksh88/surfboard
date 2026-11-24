// Spring physics for the Grid header's pill splitting into a folder button and
// a search field, and merging back. Pure functions over a small state object,
// so the motion can be stepped by a frame clock or by tests.
//
// Geometry `g`: { width, pill, size, field, exponent, reach, junction } in
// logical px; the exponent is the glass corner's (GlassBlob.cornerExponent; the
// user's glass if absent), reach and junction its continuous caps'
// (GlassBlob.capReach, capJunctionExponent; plain corners if absent). At rest closed, the folder capsule lies inside the pill (union
// = pill); at rest open, it sits at x 0 and the field fills the right `field`
// px.
//
// Goo: the capsules combine as a plain union, joined by a liquid bridge
// between their facing caps: the region between the caps bounded above and
// below by circular arcs tangent to both (arcs of a fillet circle), so every
// junction is concave and tangent and the waist, the arcs' lowest point, is
// round; nothing ever rises above the capsules. One signed waist sets it: the
// bridge's half-height at its narrowest, negative once parted. Joined, the
// fillet radius is fixed, so the bridge thins as the capsules part and
// flattens into the pill as they fuse. As it thins it melts, over several
// frames, into a field blend of the two capsules (a quadratic smooth union:
// metaballs, as a blur-and-threshold goo filter draws them), whose waist
// narrows into an X before the break. Opening, the waist pinches as a liquid
// thread does, its width falling with the square root of the time left, so it
// is hair-thin for a few milliseconds at most. Parted, each facing side is a
// convex, lemon-like swelling whose point blunts as it recedes, easing out
// like surface tension pulling it in. Closing runs the other way: the facing
// sides swell towards each other, touch and the bridge widens from the touch.

var folderSpring = { stiffness: 200, damping: 18 };   // opening: ~7% overshoot, then settle
// Closing, the folder glides home without overshoot: its glyph rides the
// capsule and would run into the search glyph. The pill still bounces.
var folderCloseSpring = { stiffness: 200, damping: 26 };
var fieldSpring = { stiffness: 260, damping: 24 };
var wobbleSpring = { stiffness: 420, damping: 9 };    // lightly damped jelly
var mergeSpring = { stiffness: 1100, damping: 66 };   // coalescing: quick, then easing in
var joinFillet = 14;          // fillet radius of the joined bridge (px)
var flatOverlap = 20;         // overlap (px) by which the joined bridge is flat
// Closing, the bridge flattens over more of the overlap, riding the folder's
// own slowing home: over 20 px, while the folder still crossed 1.5 px a
// frame, the arcs flattened in a surge and stopped within ~35 ms. The span in
// use (s.flatSpan) eases between the two over flatSpanTime, so a reversal
// mid-motion does not jump.
var closingFlatOverlap = 38;
var flatSpanTime = 0.06;
// Below meltHigh the arcs melt into the field blend, which alone shapes the
// bridge below meltLow and the parted swellings.
var meltHigh = 11;
var meltLow = 4;
var pinchGap = 9;             // opening: the bridge pinches past this gap
var settleGap = 2;            // ...or once the folder slows with any gap
// Pinching, the waist narrows as a liquid thread does, ever faster into the
// break: pinchSpeed * (time left)^pinchShape px, from the waist it had when
// the pinch began. Closing, a fresh bridge widens steadily from the touch.
var pinchSpeed = 36;          // px / s^pinchShape
var pinchShape = 0.5;
// Parted, the swellings recede on an exponential ease-out with this time
// constant (s), gone after retractTime; closing, they grow the same way.
var recedeTime = 0.065;
var retractTime = 0.26;
var mergeGap = 14;            // closing: the facing sides swell below this gap
var snapKick = 12;            // wobble velocity from a snap
var stretchPerSpeed = 1 / 2600;
var maxStretch = 0.16;
// The stretch follows the speed through a critically damped spring (90 rad/s:
// 90% in about 43 ms), so it eases in from rest: from the open rest the
// folder's spring gives it 294 px/s on its first frame at 144 Hz, and a
// stretch read straight off the speed squashed it 5.5% at once and to the
// cap on the second frame.
var stretchSpring = { stiffness: 8100, damping: 180 };
var wobbleSquash = 0.1;
// Swelling, after a reference film of a round button splitting into two pills
// and merging back (2026-11-24, measured frame by frame): while they part or
// merge the blobs swell about a quarter, peaking ~150 ms in, level again by
// ~300 ms, and settle through one small undershoot (-3%) by ~500 ms. The
// swell follows the folder's speed (swellGain of its size per swellSpeed
// px/s for a swellTravel px flight; its speed scales with its travel)
// through a spring fitted to the film, so a reversal carries on smoothly. Both capsules swell alike, about their centre line (the field
// in height), so their facing caps stay one size, as the bridge assumes.
var swellSpring = { stiffness: 450, damping: 19 };   // damping ratio 0.45
var swellSpeed = 1500;
var swellTravel = 212;
var swellGain = 0.28;
var maxDrive = 1.25;
var fieldRecoil = 5;          // px the field's end gives with the wobble
var maxStep = 1 / 240;        // integration substep (s)
// The user's glass corner (tooltip corner ratio 0.6073) as a p-norm exponent.
var defaultExponent = -1 / Math.log2(0.5 + 0.375 * 0.6073);

function smoothstep(a, b, x) {
    var t = Math.max(0, Math.min(1, (x - a) / (b - a)));
    return t * t * (3 - 2 * t);
}

function targets(open, g) {
    return open ? { folder: 0, field: g.width - g.field }
                : { folder: g.width - g.pill, field: g.width - g.pill };
}

// Rest: closed, fully joined (the folder inside the pill draws no bridge);
// open, parted.
function create(open, g) {
    var t = targets(open, g);
    return { folder: t.folder, folderV: 0, field: t.field, fieldV: 0,
             goo: open ? 0 : 1, gooV: 0, pinching: false, pinchFrom: 0, pinchTime: 0,
             parted: open, wobble: 0, wobbleV: 0, stretch: 0, stretchV: 0,
             swell: 0, swellV: 0,
             flatSpan: open ? closingFlatOverlap : flatOverlap, snaps: 0 };
}

function gapOf(s, g) {
    return s.field - (s.folder + g.size);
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
        s.flatSpan += ((open ? flatOverlap : closingFlatOverlap) - s.flatSpan) * (1 - Math.exp(-h / flatSpanTime));
        r = spring(s.stretch, s.stretchV, Math.min(maxStretch, Math.abs(s.folderV) * stretchPerSpeed), stretchSpring, h);
        s.stretch = Math.max(0, Math.min(maxStretch, r[0])); s.stretchV = r[1];
        var drive = Math.min(maxDrive, Math.abs(s.folderV) / swellSpeed * swellTravel / Math.max(1, g.width - g.pill));
        r = spring(s.swell, s.swellV, swellGain * drive, swellSpring, h);
        s.swell = r[0]; s.swellV = r[1];
        var gap = gapOf(s, g);
        if (open) {
            // Pinch once stretched far enough, or once the folder settles apart;
            // a started pinch runs to the end even if the bounce narrows the gap.
            if (!s.pinching && s.goo > 0 && (gap > pinchGap || (gap > settleGap && Math.abs(s.folderV) < 30))) {
                if (s.goo > 0.5) {
                    s.pinchFrom = Math.max(0, waistOf(s, g));
                    s.pinchTime = Math.max(maxStep, Math.pow(s.pinchFrom / pinchSpeed, 1 / pinchShape));
                    s.goo = 1;
                }
                s.pinching = true;
                s.gooV = 0;
            }
            if (s.pinching) {
                // goo 1 .. 0.5 thins the waist to the break; 0.5 .. 0 lets
                // the swellings recede.
                s.goo = Math.max(0, s.goo - h * 0.5 / (s.goo > 0.5 ? s.pinchTime : retractTime));
                if (s.goo <= 0) s.pinching = false;
            }
        } else {
            if (s.pinching) {
                // Carry on merging from the waist the pinch had reached.
                if (s.goo > 0.5) {
                    var b = bounds(s, g), w = waistOf(s, g);
                    s.goo = 0.5 + 0.5 * Math.max(0, Math.min(1, w / Math.max(1e-6, b.joined)));
                }
                s.pinching = false;
            }
            if (gap < mergeGap || s.goo > 0) {
                r = spring(s.goo, s.gooV, 1, mergeSpring, h);
                s.goo = Math.max(0, Math.min(1, r[0])); s.gooV = r[1];
            }
        }
        // The waist crossing zero is the break (or the join).
        var parted = waistOf(s, g) < 0;
        if (parted && !s.parted && open) {
            s.snaps++;
            s.wobbleV += snapKick;
        }
        s.parted = parted;
        r = spring(s.wobble, s.wobbleV, 0, wobbleSpring, h);
        s.wobble = r[0]; s.wobbleV = r[1];
    }
    return s;
}

function atRest(s, open, g) {
    var t = targets(open, g);
    return Math.abs(s.folder - t.folder) < 0.02 && Math.abs(s.folderV) < 0.5
        && Math.abs(s.field - t.field) < 0.02 && Math.abs(s.fieldV) < 0.5
        && Math.abs(s.goo - (open ? 0 : 1)) < 0.002 && Math.abs(s.gooV) < 0.05 && !s.pinching
        && Math.abs(s.wobble) < 0.001 && Math.abs(s.wobbleV) < 0.02
        && s.stretch < 0.001 && Math.abs(s.stretchV) < 0.05
        && Math.abs(s.swell) < 0.0005 && Math.abs(s.swellV) < 0.01;
}

// Settle exactly on the targets (called once at rest, so resting shapes land
// on whole pixels).
function settle(s, open, g) {
    var fresh = create(open, g);
    for (var key in fresh) if (key !== "snaps") s[key] = fresh[key];
    return s;
}

function rect(x, y, w, h) { return { x: x, y: y, width: w, height: h }; }

// The glass capsule distance (glassblob.frag capsuleDistance) with the
// geometry's corner: p-norm corners with its exponent (the user's glass unless
// it says), or continuous caps reaching `reach` radii along the long side, the
// exponent easing to `junction` where they meet it. The end on `facing`'s side
// (1 right, -1 left, 0 none) is that much of the way to a circle.
function capsuleDistance(px, py, r, g, facing, circle) {
    var e = g.exponent || defaultExponent, reach = g.reach || 1;
    var junctionEnd = g.junction || e;
    var hx = r.width / 2, hy = r.height / 2, rad = Math.min(hx, hy);
    var w = facing && circle > 0 && (px - r.x - hx) * facing > 0 ? circle : 0;
    if (w > 0) {
        e += (2 - e) * w;
        junctionEnd += (2 - junctionEnd) * w;
        reach += (1 - reach) * w;
    }
    var cx = Math.abs(px - r.x - hx), cy = Math.abs(py - r.y - hy);
    if (reach <= 1 && junctionEnd === e) {
        var qx0 = cx - hx + rad, qy0 = cy - hy + rad;
        var ox = Math.max(qx0, 0), oy = Math.max(qy0, 0);
        var corner = ox === 0 && oy === 0 ? 0 : Math.pow(Math.pow(ox, e) + Math.pow(oy, e), 1 / e);
        return corner + Math.min(Math.max(qx0, qy0), 0) - rad;
    }
    var wide = hx >= hy;
    var lx = wide ? hx : hy, ly = wide ? hy : hx, ax = wide ? cx : cy, ay = wide ? cy : cx;
    var bx = Math.min(rad * reach, lx), by = rad;
    var stretch = reach > 1 ? Math.max(0, Math.min(1, (bx / rad - 1) / (reach - 1))) : 0;
    var qx = ax - lx + bx, qy = ay - ly + by;
    if (qx <= 0 && qy <= 0) return Math.max(qx - bx, qy - by);
    var ux = Math.max(qx, 0) / bx, uy = Math.max(qy, 0) / by;
    var t = Math.atan2(uy, ux) * 2 / Math.PI;
    var junction = e + (junctionEnd - e) * stretch;
    var n = e + (junction - e) * t * t * (3 - 2 * t);
    var f = Math.pow(Math.pow(ux, n) + Math.pow(uy, n), 1 / n);
    var k = Math.pow(f, 1 - n);
    var gx = k * Math.pow(ux, n - 1) / bx, gy = k * Math.pow(uy, n - 1) / by;
    return (f - 1) / Math.max(Math.sqrt(gx * gx + gy * gy), 1e-6);
}

// Quadratic polynomial smooth minimum: a blend of radius k. Of the usual
// smooth minimums it draws the goo filter's lemon-shaped tips most closely.
function smin(a, b, k) {
    if (!(k > 0)) return Math.min(a, b);
    var h = Math.max(k - Math.abs(a - b), 0) / k;
    return Math.min(a, b) - h * h * k / 4;
}

// The field blend's signed waist at radius k: its half-height at the middle
// of the caps' gap, or, parted, minus how far that point lies outside.
function fieldWaist(c, caps, k, g, cy) {
    var xm = (caps.x1 + caps.r1 + caps.x2 - caps.r2) / 2;
    var at = function (y) { return smin(capsuleDistance(xm, y, c.folder, g), capsuleDistance(xm, y, c.field, g), k); };
    var mid = at(cy);
    if (mid > 0) return -mid;
    var lo = 0, hi = Math.min(c.folder.height, c.field.height) / 2 + 2;
    for (var i = 0; i < 24; i++) {
        var m = (lo + hi) / 2;
        if (at(cy - m) <= 0) lo = m; else hi = m;
    }
    return lo;
}

// The field radius giving a waist w (the waist grows with the radius).
function fieldRadiusFor(c, caps, w, g, cy) {
    var lo = 0, hi = 4 * (caps.x2 - caps.x1) + 8;
    if (fieldWaist(c, caps, lo, g, cy) >= w) return 0;
    for (var i = 0; i < 28; i++) {
        var m = (lo + hi) / 2;
        if (fieldWaist(c, caps, m, g, cy) < w) lo = m; else hi = m;
    }
    return (lo + hi) / 2;
}

// The capsules' facing caps as circles on the centre line: centres x1 < x2.
function capsOf(folder, field) {
    var r1 = Math.min(folder.width, folder.height) / 2, r2 = Math.min(field.width, field.height) / 2;
    return { x1: folder.x + folder.width - r1, r1: r1, x2: field.x + r2, r2: r2 };
}

// The fillet circle of radius k tangent to both caps (outside them), above the
// centre line: its centre's x and height. Null when the caps are too far apart
// for one.
function fillet(caps, k) {
    var d = caps.x2 - caps.x1, a = caps.r1 + k, b = caps.r2 + k;
    if (d <= 1e-6 || a + b < d) return null;
    var px = (d * d + a * a - b * b) / (2 * d);
    return { x: caps.x1 + px, height: Math.sqrt(Math.max(0, a * a - px * px)) };
}

// Signed waist of the bridge with fillet radius k: the arc's lowest point
// above the centre line, negative once the arcs cut it.
function waistFor(caps, k) {
    var f = fillet(caps, k);
    return f ? f.height - k : -Infinity;
}

// The fillet radius giving a waist w (the waist grows with the radius).
function radiusFor(caps, w) {
    var d = caps.x2 - caps.x1;
    var lo = Math.max(0, (d - caps.r1 - caps.r2) / 2), hi = 1e4;
    if (w <= waistFor(caps, lo)) return lo;
    if (w >= waistFor(caps, hi)) return hi;
    for (var i = 0; i < 60; i++) {
        var mid = (lo + hi) / 2;
        if (waistFor(caps, mid) < w) lo = mid; else hi = mid;
    }
    return (lo + hi) / 2;
}

// The capsules at this state, before the bridge.
function capsules(s, g) {
    var gap = gapOf(s, g);
    // The folder stretches along its flight only once it has left the pill;
    // inside, a shorter capsule would leave a step in the outline.
    var stretch = (s.stretch || 0) * smoothstep(-6, 6, gap);
    var sx = (1 + stretch) * (1 + wobbleSquash * s.wobble);
    var sy = (1 - stretch * 0.5) * (1 - wobbleSquash * s.wobble);
    // Swollen, the folder grows away from the field (its facing end stays),
    // as the field grows in height only (its ends stay): the gap between
    // them, and so the bridge's timing, is the unswollen one.
    var grow = Math.max(0.5, 1 + (s.swell || 0));
    var right = s.folder + g.size * (1 + sx) / 2;
    var fw = g.size * sx * grow, fh = g.size * sy * grow, swollen = g.size * grow;
    var fieldX = s.field + fieldRecoil * s.wobble;
    return { folder: rect(right - fw, (g.size - fh) / 2, fw, fh),
             field: rect(fieldX, (g.size - swollen) / 2, g.width - fieldX, swollen), sx: sx, sy: sy,
             folderLeft: right - g.size * sx };
}

// The joined bridge's waists at this state: `joined` with the fixed fillet
// (flat once the caps have fused), `least` where overlapping caps stop
// thinning (0 once they are apart); `gap` between the caps.
function bounds(s, g) {
    var c = capsules(s, g);
    var caps = capsOf(c.folder, c.field);
    var d = caps.x2 - caps.x1;
    if (d <= 1e-6) return { touching: true, least: caps.r1, joined: caps.r1, gap: -caps.r1 - caps.r2 };
    var gap = d - caps.r1 - caps.r2;
    var joined = waistFor(caps, joinFillet);
    joined += (waistFor(caps, 1e4) - joined) * smoothstep(0, s.flatSpan || flatOverlap, -gap);
    var least = gap >= 0 ? 0 : waistFor(caps, joinFillet * 0.5 * smoothstep(0, 8, -gap));
    return { touching: false, least: least, joined: joined, gap: gap };
}

// How far the facing sides swell towards touching (0 .. 1) at the parted
// clock v (1 at the break, 0 once gone): an exponential ease-out in time.
function swell(v) {
    var end = Math.exp(-retractTime / recedeTime);
    return Math.max(0, (Math.exp(-(1 - v) * retractTime / recedeTime) - end) / (1 - end));
}

// The waist `goo` asks for: 1, joined with the fixed fillet; 0.5, the break;
// 0, apart, the swellings gone. Overlapping caps never part: they keep a
// rounded junction, flattening out as they fuse.
function waistOf(s, g) {
    var b = bounds(s, g);
    if (b.touching) return b.least;
    var gap = b.gap, least = b.least;
    var f = 2 * s.goo - 1;
    if (s.goo >= 0.5) {
        return s.pinching ? Math.max(least, s.pinchFrom * Math.pow(f, pinchShape))
                          : Math.max(least, b.joined * f);
    }
    if (gap < 0) return least;
    // Parted, each facing side reaches `reach` towards the other (half the
    // gap at the touch). Along the centre line the capsule distances run
    // straight, so the field blend reaching that far has radius
    // gap + 2 sqrt(reach (gap - reach)), and the waist it draws (minus the
    // gap's midpoint distance) is a quarter of that less half the gap.
    var reach = gap / 2 * swell(2 * s.goo);
    return Math.sqrt(reach * (gap - reach)) / 2 - gap / 4;
}

// How far the facing ends (the folder's right, the field's left) are circles:
// the bridge's fillet arcs and flat top are tangent to circular caps, so while
// they show those ends are circles (continuous caps would leave a notch where
// an arc ends and a dip beside the flat top). They ease back as the arcs melt
// into the field blend and as the folder docks; free ends and the resting pill
// keep their continuous caps.
function facingCircle(bridge, melt, g) {
    if (!((g.reach || 1) > 1) || !(bridge.radius > 0)) return 0;
    return (1 - melt) * smoothstep(0, 3, bridge.x2 - bridge.x1);
}

// How far the folder stands out past the field's end (unswollen, as the
// merge's timing has it) or top.
function folderOut(c) {
    return Math.max(c.field.x - c.folderLeft, (c.folder.height - c.field.height) / 2, 0);
}

// With continuous caps, once the folder is merged (the bridge flat, the
// folder within mergedLead px of home) the pair is drawn as one pill from the
// folder's end to the field's (the shader's pillMerge), so the pill's
// continuous cap is on through the merge's end rather than turning up once
// the folder is home; between mergedLead and partingLead px the two shapes
// morph, while the folder still travels fast. Merged, the folder shows only
// where its squash stands it out of that pill by more than folderSlack px:
// twice its overhang above and below, so the bounce shows and a still folder
// does not.
var mergedLead = 14;
var partingLead = 24;
// Closing, the bridge is flat only later (closingFlatOverlap), so the morph
// runs from 16 to 3 px out, alongside the last of the flattening.
var closingMergedLead = 3;
var closingPartingLead = 16;
function pillMerge(s, c, g) {
    if (!((g.reach || 1) > 1)) return 0;
    var k = Math.max(0, Math.min(1, ((s.flatSpan || flatOverlap) - flatOverlap) / (closingFlatOverlap - flatOverlap)));
    var lo = mergedLead + (closingMergedLead - mergedLead) * k;
    var hi = partingLead + (closingPartingLead - partingLead) * k;
    return 1 - smoothstep(lo, hi, c.field.x - c.folderLeft);
}

function folderSlack(c) {
    return 2 * Math.max(0, (c.folder.height - c.field.height) / 2);
}

// The folder's share of the per-capsule terms (each capsule's bell, ring and
// fades; the shader's firstShare): none once home, where the pill's own apply,
// all of it from restReach px out. Without it those terms switched in one
// frame as the bridge appeared or went, its width setting how they blend.
var restReach = 6;
function folderShare(c) {
    return smoothstep(0, restReach, folderOut(c));
}

// Where the field's contents start: its end without the wobble's recoil,
// which jiggles the glass's end a px either way for about a second after the
// break (the text rode it and shook), and on its resting place once within
// contentSnap px of it. The field's own spring creeps onto its place from
// either side by thousandths of a px, and its text, a half device px in at
// 1.5, flipped a whole px as it crossed (0.8 s into an opening).
var contentSnap = 0.25;
function contentX(s, g) {
    var rests = [g.width - g.field, g.width - g.pill];
    for (var i = 0; i < rests.length; i++)
        if (Math.abs(s.field - rests[i]) < contentSnap) return rests[i];
    return s.field;
}

// Capsules and bridge for GlassBlob, plus the folder glyph's squash and the
// opening progress (0 closed .. 1 open, beyond on overshoot). The bridge: the
// facing cap centres x1 < x2 (the blends' extent, given even without one)
// and the upper fillet circle's centre (x, height above the centre line) and
// radius (zero: none). `melt` (0 .. 1) fades the outline into the field blend
// of radius `meltRadius`. `waist` is the signed waist they were built for.
function shapes(s, g) {
    var c = capsules(s, g);
    var caps = capsOf(c.folder, c.field);
    var bridge = { x1: caps.x1, x2: caps.x2, x: 0, height: 0, radius: 0 };
    var waist = waistOf(s, g);
    var gap = caps.x2 - caps.x1 - caps.r1 - caps.r2;
    var cy = g.size / 2;
    var melt = 0, meltRadius = 0;
    if (caps.x2 - caps.x1 > 1e-3) {
        if (waist > 0) {
            var k = radiusFor(caps, waist);
            var f = fillet(caps, k);
            if (f && k > 1e-3) bridge = { x1: caps.x1, x2: caps.x2, x: f.x, height: f.height, radius: k };
        }
        if (waist < meltHigh) {
            melt = 1 - smoothstep(meltLow, meltHigh, waist);
            // Joined, the blend's radius gives the arcs' waist, so the two
            // agree while one melts into the other. (Near the break it would
            // lift the shoulders a little; the shader clips it to the pill's
            // own top and bottom lines.)
            if (waist >= 0) {
                meltRadius = fieldRadiusFor(c, caps, waist, g, cy);
            } else if (gap > 0) {
                // Parted: the radius drawing this waist, exactly (see
                // waistOf); one no wider than the gap adds nothing.
                meltRadius = 2 * gap + 4 * waist;
                if (meltRadius <= gap + 1e-6) { melt = 0; meltRadius = 0; }
            }
        }
    }
    var closedX = g.width - g.pill;
    return {
        folder: c.folder, field: c.field, bridge: bridge, neckY: g.size / 2, waist: waist,
        melt: melt, meltRadius: meltRadius,
        folderScaleX: c.sx, folderScaleY: c.sy,
        contentX: contentX(s, g),
        pillMerge: pillMerge(s, c, g),
        folderSlack: folderSlack(c),
        folderShare: folderShare(c),
        facingCircle: facingCircle(bridge, melt, g),
        progress: closedX > 0 ? (closedX - s.folder) / closedX : 1
    };
}

// The outline GlassBlob draws for `shapes()` output: glassblob.frag's
// distance field (the capsules, the fillet-arc bridge, the melt into the
// field blend, the merged pill), negative inside. It leaves out the shader's
// melt rescale, which keeps the outline in place. The motion's geometry tests
// run on this mirror; GlassBlobTest.qml checks the shader draws the same.
function bridgeDistance(b, cy, px, py) {
    if (!(b.radius > 0)) return 1e5;
    var vx = px - b.x, vy = Math.abs(py - cy) - b.height;
    // Inside the wedge from the fillet circle's centre to both cap centres.
    if ((b.x1 - b.x) * vy + b.height * vx < 0 || -vx * b.height - vy * (b.x2 - b.x) < 0) return 1e5;
    return b.radius - Math.sqrt(vx * vx + vy * vy);
}

function outlineDistance(shape, px, py, g) {
    var w = shape.facingCircle || 0;
    var b = capsuleDistance(px, py, shape.field, g, -1, w);
    var a = capsuleDistance(px, py, shape.folder, g, 1, w);
    var d = Math.min(a, b, bridgeDistance(shape.bridge, shape.neckY, px, py));
    if (shape.melt > 0) {
        var field = smin(a, b, shape.meltRadius);
        field = Math.max(field, Math.abs(py - shape.neckY) - Math.max(shape.folder.height, shape.field.height) / 2);
        d += (field - d) * shape.melt;
    }
    var m = shape.pillMerge || 0;
    if (m > 0) {
        var left = Math.min(shape.folder.x, shape.field.x);
        var pill = rect(left, shape.field.y, shape.field.x + shape.field.width - left, shape.field.height);
        var joined = capsuleDistance(px, py, pill, g);
        var merged = Math.min(joined, b, Math.max(a, joined - shape.folderSlack));
        d += (merged - d) * m;
    }
    return d;
}
