// Logical pixels shared by Fan's window sizing and its item layout.
var iconSize = 64;
var step = 78;
var topPadding = 64; // room for the highest rotated filename, not just its icon
var bottomPadding = 12;
var labelGap = 14;
var labelWidth = 260;
var bend = 75;
// The top row sits `bend` right of the bottom one; its tilted corners keep this
// clearance from the window edge.
var edgeClearance = 46;
// Grows with the curve, keeping the label room the 420 px window had at bend 64.
var windowWidth = 420 + bend - 64;

function heightForSlots(slots) {
    return topPadding + iconSize + bottomPadding + Math.max(0, slots - 1) * step;
}

function itemLimit(availableHeight, requested) {
    // Reserve one slot for Open in Dolphin. Selection still has a hard cap of 50.
    const slots = 1 + Math.floor((availableHeight - heightForSlots(1)) / step);
    return Math.max(1, Math.min(50, requested, slots - 1));
}

function originX(width) { return Math.max(iconSize / 2, width - bend - edgeClearance); }

function maximumLabelWidth(width) {
    return Math.max(0, Math.min(labelWidth, originX(width) - iconSize / 2 - labelGap - 12));
}

function pose(progress, index, count) {
    const delay = count > 1 ? 0.12 * index / (count - 1) : 0;
    return Math.max(0, Math.min(1, (progress - delay) / (1 - delay)));
}

function span(count) { return Math.max(8, count - 1); }

function offset(index, count) {
    const t = index / span(count);
    return bend * t * t;
}

// Rows stand normal to the curve: each turns by the tangent's angle from
// vertical, d(offset)/d(height) with height = index * step.
function angle(index, count) {
    const t = index / span(count);
    return Math.atan(2 * bend * t / (span(count) * step)) * 180 / Math.PI;
}
