// Logical pixels shared by Fan's window sizing and its item layout.
var iconSize = 64;
var step = 78;
var topPadding = 64; // room for the highest rotated filename, not just its icon
var bottomPadding = 12;
var labelGap = 14;
var labelWidth = 260;
var bend = 64;
var tilt = 14;

function heightForSlots(slots) {
    return topPadding + iconSize + bottomPadding + Math.max(0, slots - 1) * step;
}

function itemLimit(availableHeight, requested) {
    // Reserve one slot for Open in Dolphin. Selection still has a hard cap of 50.
    const slots = 1 + Math.floor((availableHeight - heightForSlots(1)) / step);
    return Math.max(1, Math.min(50, requested, slots - 1));
}

function originX(width) { return Math.max(iconSize / 2, width - 110); }

function maximumLabelWidth(width) {
    return Math.max(0, Math.min(labelWidth, originX(width) - iconSize / 2 - labelGap - 12));
}

function pose(progress, index, count) {
    const delay = count > 1 ? 0.12 * index / (count - 1) : 0;
    return Math.max(0, Math.min(1, (progress - delay) / (1 - delay)));
}

function offset(index, count) {
    const t = index / Math.max(8, count - 1);
    return bend * t * t;
}

function angle(index, count) { return tilt * index / Math.max(8, count - 1); }
