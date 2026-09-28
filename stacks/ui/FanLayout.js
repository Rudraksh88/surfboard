// Logical pixels shared by Fan's window sizing and its item layout.
var iconSize = 64;
var step = 78;
var topPadding = 64; // room for the highest rotated filename, not just its icon
var bottomPadding = 12;
var labelGap = 14;
var labelWidth = 260;
// The top row sits `bend` right of the bottom one (Settings → Stacks → Fan
// curve, FanStyle.bend); the user's accepted curve is the default. Functions
// that depend on it take it last and fall back to this.
var defaultBend = 75;
// The tilted top corners keep this clearance from the window edge.
var edgeClearance = 46;

function bendOr(bend) { return typeof bend === "number" && isFinite(bend) ? Math.max(0, bend) : defaultBend; }

// Grows with the curve, keeping the label room the 420 px window had at bend 64.
function windowWidth(bend) { return 420 + bendOr(bend) - 64; }

// A stronger curve tilts the top row further, and its longest filename rises
// with it: at rest by (46 + label) sin θ + 16 cos θ above the icon's centre,
// θ being the top row's tilt (steepest when nine rows span the curve). Past
// the accepted curve's needs the top padding grows to keep that corner 2 px
// inside the window; up to about bend 85 it stays at 64.
function topPaddingFor(bend) {
    const theta = Math.atan(2 * bendOr(bend) / (8 * step));
    const label = Math.min(labelWidth, maximumLabelWidth(windowWidth(bend), bend));
    const rise = (iconSize / 2 + labelGap + label) * Math.sin(theta) + 16 * Math.cos(theta);
    return Math.max(topPadding, Math.ceil(rise - iconSize / 2 + 2));
}

function heightForSlots(slots, bend) {
    return topPaddingFor(bend) + iconSize + bottomPadding + Math.max(0, slots - 1) * step;
}

function itemLimit(availableHeight, requested, bend) {
    // Reserve one slot for Open in Dolphin. Selection still has a hard cap of 50.
    const slots = 1 + Math.floor((availableHeight - heightForSlots(1, bend)) / step);
    return Math.max(1, Math.min(50, requested, slots - 1));
}

function originX(width, bend) { return Math.max(iconSize / 2, width - bendOr(bend) - edgeClearance); }

function maximumLabelWidth(width, bend) {
    return Math.max(0, Math.min(labelWidth, originX(width, bend) - iconSize / 2 - labelGap - 12));
}

function pose(progress, index, count) {
    const delay = count > 1 ? 0.12 * index / (count - 1) : 0;
    return Math.max(0, Math.min(1, (progress - delay) / (1 - delay)));
}

function span(count) { return Math.max(8, count - 1); }

function offset(index, count, bend) {
    const t = index / span(count);
    return bendOr(bend) * t * t;
}

// Rows stand normal to the curve: each turns by the tangent's angle from
// vertical, d(offset)/d(height) with height = index * step.
function angle(index, count, bend) {
    const t = index / span(count);
    return Math.atan(2 * bendOr(bend) * t / (span(count) * step)) * 180 / Math.PI;
}
