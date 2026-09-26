// Grid file labels: two-line filename wrapping and the selection fill that
// follows the text rows with rounded shoulders. The fill is a port of
// createConnectedTextPath from the user's Dolphin fork
// (src/kitemviews/kitemlistwidget.cpp in dolphin-mac): each row gets its own
// rounded rectangle, neighbouring edges closer than two radii snap to the
// wider row, and the rest join with concave shoulders, so a shoulder is either
// drawn whole or merged away.

// Characters after which a filename may wrap even without a space, as
// KStringHandler::preProcessWrap allows for Dolphin's icon labels.
var breakAfter = "_-.,;:!?/\\)]}+=~@#$%&*|";

function breakPositions(name) {
    var positions = [];
    for (var i = 0; i < name.length - 1; ++i) {
        var c = name.charAt(i);
        if (c === " " || breakAfter.indexOf(c) >= 0) positions.push(i + 1);
    }
    return positions;
}

// Up to two lines: the longest prefix that fits and ends at a break (or, with
// none, at any character), then the rest, middle-elided so the extension
// survives. `measure(text)` and `elideMiddle(text, width)` come from the
// label's font.
function wrapName(name, maxWidth, measure, elideMiddle) {
    if (!name || measure(name) <= maxWidth) return [name || ""];
    var cut = 0;
    var positions = breakPositions(name);
    for (var i = positions.length - 1; i >= 0; --i) {
        if (measure(name.slice(0, positions[i]).replace(/\s+$/, "")) <= maxWidth) {
            cut = positions[i];
            break;
        }
    }
    if (!cut) {
        cut = 1;
        while (cut < name.length && measure(name.slice(0, cut + 1)) <= maxWidth) ++cut;
    }
    var first = name.slice(0, cut).replace(/\s+$/, "");
    var rest = name.slice(cut).replace(/^\s+|\s+$/g, "");
    if (!rest) return [first];
    return [first, measure(rest) <= maxWidth ? rest : elideMiddle(rest, maxWidth)];
}

// Rows as {width, top, height} (text box, centred on `centerX`) become padded
// rectangles {left, top, right, bottom}.
function rowRects(rows, centerX, padX, padY) {
    var rects = [];
    for (var i = 0; i < rows.length; ++i) {
        var row = rows[i];
        rects.push({
            left: centerX - row.width / 2 - padX,
            right: centerX + row.width / 2 + padX,
            top: row.top - padY,
            bottom: row.top + row.height + padY
        });
    }
    return rects;
}

// Snap neighbouring edges closer than 2r to the wider one, repeating until
// stable (Dolphin's loop). Returns new rectangles.
function mergeEdges(rects, r) {
    var out = rects.map(function (rect) {
        return { left: rect.left, right: rect.right, top: rect.top, bottom: rect.bottom };
    });
    var minDiff = 2 * r;
    var changed = true;
    while (changed) {
        changed = false;
        for (var i = 0; i < out.length - 1; ++i) {
            var curr = out[i], next = out[i + 1];
            var rightDiff = Math.abs(next.right - curr.right);
            if (rightDiff > 0.01 && rightDiff < minDiff) {
                curr.right = next.right = Math.max(curr.right, next.right);
                changed = true;
            }
            var leftDiff = Math.abs(next.left - curr.left);
            if (leftDiff > 0.01 && leftDiff < minDiff) {
                curr.left = next.left = Math.min(curr.left, next.left);
                changed = true;
            }
        }
    }
    return out;
}

function fmt(v) { return Math.round(v * 1000) / 1000; }

// SVG path of the connected rows (quadratic corners of radius r, as in the
// Dolphin fork). Rows must be at least 2r tall.
function connectedPath(rects, r) {
    if (!rects.length) return "";
    var d = [];
    function M(x, y) { d.push("M " + fmt(x) + " " + fmt(y)); }
    function L(x, y) { d.push("L " + fmt(x) + " " + fmt(y)); }
    function Q(cx, cy, x, y) { d.push("Q " + fmt(cx) + " " + fmt(cy) + " " + fmt(x) + " " + fmt(y)); }
    if (rects.length === 1) {
        var o = rects[0];
        M(o.left + r, o.top); L(o.right - r, o.top); Q(o.right, o.top, o.right, o.top + r);
        L(o.right, o.bottom - r); Q(o.right, o.bottom, o.right - r, o.bottom);
        L(o.left + r, o.bottom); Q(o.left, o.bottom, o.left, o.bottom - r);
        L(o.left, o.top + r); Q(o.left, o.top, o.left + r, o.top);
        return d.join(" ") + " Z";
    }
    var rows = mergeEdges(rects, r);
    function joint(upper, lower) { return (upper.bottom + lower.top) / 2; }
    var first = rows[0], last = rows[rows.length - 1];
    M(first.left + r, first.top);
    L(first.right - r, first.top);
    Q(first.right, first.top, first.right, first.top + r);
    for (var i = 0; i < rows.length - 1; ++i) {
        var curr = rows[i], next = rows[i + 1];
        var jy = joint(curr, next);
        var diff = next.right - curr.right;
        if (Math.abs(diff) < 0.1) continue;
        // Wider next row: concave shoulder out; narrower: convex corner in.
        var dir = diff > 0 ? 1 : -1;
        L(curr.right, jy - r);
        Q(curr.right, jy, curr.right + dir * r, jy);
        L(next.right - dir * r, jy);
        Q(next.right, jy, next.right, jy + r);
    }
    L(last.right, last.bottom - r);
    Q(last.right, last.bottom, last.right - r, last.bottom);
    L(last.left + r, last.bottom);
    Q(last.left, last.bottom, last.left, last.bottom - r);
    for (var k = rows.length - 1; k > 0; --k) {
        var lower = rows[k], upper = rows[k - 1];
        var ky = joint(upper, lower);
        var ldiff = upper.left - lower.left;
        if (Math.abs(ldiff) < 0.1) continue;
        var ldir = ldiff < 0 ? -1 : 1;
        L(lower.left, ky + r);
        Q(lower.left, ky, lower.left + ldir * r, ky);
        L(upper.left - ldir * r, ky);
        Q(upper.left, ky, upper.left, ky - r);
    }
    L(first.left, first.top + r);
    Q(first.left, first.top, first.left + r, first.top);
    return d.join(" ") + " Z";
}
