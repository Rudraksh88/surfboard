// The magnified row's layout and its continuity while tiles enter and leave
// mid-hover (Magnifier.qml). Pure functions, tested in
// stacks/dock-zoom-row.test.mjs.

// The row about its centre: each tile's rest centre and magnified centre,
// their difference (the shift a tile draws with), the rest and magnified
// totals. `scales` are per tile (1 for a separator).
export function magnifiedRow(widths, scales, gap) {
    const n = widths.length;
    const gaps = Math.max(0, n - 1) * gap;
    const rest = widths.reduce((a, v) => a + v, 0) + gaps;
    const drawn = widths.map((w, i) => w * scales[i]);
    const total = drawn.reduce((a, v) => a + v, 0) + gaps;
    const restCentres = [];
    const centres = [];
    let x = -rest / 2;
    let m = -total / 2;
    for (let i = 0; i < n; i++) {
        restCentres.push(x + widths[i] / 2);
        centres.push(m + drawn[i] / 2);
        x += widths[i] + gap;
        m += drawn[i] + gap;
    }
    return { rest, total, restCentres, centres, shifts: centres.map((c, i) => c - restCentres[i]) };
}

// One frame of the per-tile shape smoothing, by tile key: each shape moves
// `alpha` of the way to its target, landing on it within `epsilon`. Without
// earlier shapes (a new hover) the shapes start on their targets; a tile
// entering mid-hover starts at 0 and grows in, so the others keep theirs (an
// array by slot, reset on any change of length, snapped them all at once).
// Returns the shapes in row order, by key, and whether any still moves.
export function smoothShapes(previous, keys, targets, alpha, epsilon = 0.001) {
    const byKey = {};
    const shapes = [];
    let moving = false;
    for (let i = 0; i < keys.length; i++) {
        const target = targets[i];
        let value;
        if (!previous) value = target;
        else {
            const from = previous[keys[i]] === undefined ? 0 : previous[keys[i]];
            value = from + (target - from) * alpha;
            if (Math.abs(target - value) < epsilon) value = target;
        }
        if (value !== target) moving = true;
        byKey[keys[i]] = value;
        shapes.push(value);
    }
    return { shapes, byKey, moving };
}

// The shift a tile at scale 1 takes in the magnified row, from a neighbour's
// pose: right of `left` ({shift, width, scale}) or, without one, left of
// `right`. A tile that entered since the last frame has no pose yet; this
// places it where the next frame's layout will (its own scale is 1 then).
export function entryShift(left, right) {
    if (left) return left.shift + left.width * (left.scale - 1) / 2;
    if (right) return right.shift - right.width * (right.scale - 1) / 2;
    return 0;
}

// Whether two poses by tile key ({scale, shift}) draw the same row, within
// `epsilon`: a row wake under a parked cursor that moved nothing keeps the
// held pose's exact rasters (Magnifier.qml).
export function samePoses(a, b, epsilon = 1e-4) {
    if (!a || !b) return false;
    const keys = Object.keys(a);
    if (keys.length !== Object.keys(b).length) return false;
    for (const key of keys) {
        const p = a[key], q = b[key];
        if (!q || Math.abs(p.scale - q.scale) > epsilon || Math.abs(p.shift - q.shift) > epsilon) return false;
    }
    return true;
}
