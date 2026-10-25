// Multiple selection in the Grid, as Dolphin does it (KItemListController and
// KItemListSelectionManager, 26.04): the marked items, a range anchor and a
// cursor, all by item id, never by row, so they survive filtering and
// reordering. ("Selection" already names the adapter's bounded pick of files,
// FolderSource.selected, so the Grid's own is "marked".) Pure functions over a
// small state object: each call takes the ids in their current order and
// leaves `s.marked`, the marked ids in that order.
//
// Marked = `fixed` plus, while a range is anchored, every item from the anchor
// to the cursor. Shift moves the cursor and so the range; anything else folds
// the range into `fixed` first.

function create() {
    return { fixed: [], anchor: "", cursor: "", ranged: false, marked: [], base: null, toggle: false };
}

function has(list, id) {
    return list.indexOf(id) >= 0;
}

function range(order, a, b) {
    var i = order.indexOf(a), j = order.indexOf(b);
    if (i < 0 || j < 0) return [];
    return order.slice(Math.min(i, j), Math.max(i, j) + 1);
}

function update(s, order) {
    // A range of one item adds nothing: Ctrl+click anchors on the item it
    // unmarks.
    var extra = s.ranged && s.anchor !== s.cursor ? range(order, s.anchor, s.cursor) : [];
    s.marked = order.filter(function (id) { return has(s.fixed, id) || has(extra, id); });
    return s;
}

function commit(s) {
    s.fixed = s.marked.slice();
    s.ranged = false;
}

function only(s, order, id) {
    s.fixed = [id];
    s.anchor = s.cursor = id;
    s.ranged = true;
    return update(s, order);
}

// A press on an item; `mods`: { ctrl, shift }. Returns true when a plain left
// press hit a marked item: the set stays for a drag or the menu, and the
// caller calls `collapse` if the press ends as a click. A right press keeps a
// marked item's set and marks only an unmarked item (modifiers aside).
function press(s, order, id, mods, right) {
    if (!has(order, id)) return false;
    if (right) {
        if (!has(s.marked, id)) only(s, order, id);
        return false;
    }
    if (mods.shift) {
        // Items marked before the range began stay marked.
        if (s.ranged && has(order, s.anchor)) {
            s.cursor = id;
            update(s, order);
            return false;
        }
        commit(s);
        if (!has(s.fixed, id)) s.fixed.push(id);
    } else if (mods.ctrl) {
        commit(s);
        var at = s.fixed.indexOf(id);
        if (at >= 0) s.fixed.splice(at, 1);
        else s.fixed.push(id);
    } else if (has(s.marked, id)) {
        commit(s);
        s.anchor = s.cursor = id;
        s.ranged = true;
        update(s, order);
        return true;
    } else {
        only(s, order, id);
        return false;
    }
    s.anchor = s.cursor = id;
    s.ranged = true;
    update(s, order);
    return false;
}

// A plain press on a marked item ended without a drag: it alone stays.
function collapse(s, order, id) {
    return has(order, id) ? only(s, order, id) : s;
}

// A key moved the cursor to `id`; with `extend` (Shift) the range runs from
// the anchor, or from the cursor if no range is anchored.
function move(s, order, id, extend) {
    if (!has(order, id)) return s;
    if (!extend) return only(s, order, id);
    if (!s.ranged || !has(order, s.anchor)) {
        commit(s);
        s.anchor = has(order, s.cursor) ? s.cursor : id;
        s.ranged = true;
    }
    s.cursor = id;
    return update(s, order);
}

function all(s, order) {
    s.fixed = order.slice();
    s.ranged = false;
    return update(s, order);
}

// A plain press on empty space or Escape: the cursor goes too, so keys start
// again from the first item.
function clear(s) {
    s.fixed = [];
    s.marked = [];
    s.anchor = s.cursor = "";
    s.ranged = false;
    return s;
}

// The rows changed (a search, a refresh): items no longer shown leave the
// selection, and the range is folded, since the same anchor and cursor could
// now span other items.
function prune(s, order) {
    s.fixed = s.marked.filter(function (id) { return has(order, id); });
    s.ranged = false;
    if (!has(order, s.anchor)) s.anchor = "";
    if (!has(order, s.cursor)) s.cursor = "";
    if (s.base) s.base = s.base.filter(function (id) { return has(order, id); });
    return update(s, order);
}

// A marquee drag from empty space: with Ctrl it toggles the items it covers,
// with Shift it adds them, otherwise it replaces the selection (the press
// already cleared it).
function marqueeStart(s, mods) {
    commit(s);
    s.base = mods.ctrl || mods.shift ? s.fixed.slice() : [];
    s.toggle = !!mods.ctrl;
    return s;
}

// The items under the marquee now; `hits` are ids.
function marqueeMove(s, order, hits) {
    var base = s.base || [];
    var added = hits.filter(function (id) { return !has(base, id); });
    s.fixed = s.toggle ? base.filter(function (id) { return !has(hits, id); }).concat(added) : base.concat(added);
    s.ranged = false;
    return update(s, order);
}

function marqueeEnd(s) {
    s.base = null;
    s.toggle = false;
    return s;
}

// The ids of the items whose thumbnail square or label rows the marquee
// touches (Dolphin's selection rectangle: the icon and text, not the whole
// cell). `band` and each cell's `rects`: { left, top, right, bottom }; a band
// of no width or height touches nothing.
function hits(band, cells) {
    if (band.right <= band.left || band.bottom <= band.top) return [];
    return cells.filter(function (cell) {
        return cell.rects.some(function (r) {
            return r.left < band.right && r.right > band.left && r.top < band.bottom && r.bottom > band.top;
        });
    }).map(function (cell) { return cell.id; });
}

// Autoscroll while a marquee is dragged near or past the top or bottom of the
// visible rows, after Dolphin's KItemListView::calculateAutoScrollingIncrement
// (per 60 Hz tick: 4 px plus depth² / 96 into a 64 px zone, at most 128 px,
// growing by at most 1 px a tick), here per second.
var edgeZone = 64;            // px inside the visible rows' top and bottom edges
var edgeMinSpeed = 240;       // px/s on entering a zone
var edgeSpeedCurve = 96 / 60; // px: the speed adds depth² / this px/s
var edgeMaxSpeed = 7680;      // px/s
var edgeAcceleration = 3600;  // px/s²

// The scroll speed (px/s, negative upwards) after `dt` s at speed `v`, with
// the pointer at `y` between the visible rows' `top` and `bottom` (same
// coordinates). Until it has scrolled once (`guard`), a marquee scrolls only
// the way it is drawn (`drawn`: its signed height), so one started inside a
// zone does not scroll at once (Dolphin).
function autoscroll(v, y, top, bottom, drawn, guard, dt) {
    var depth = 0;
    if (y < top + edgeZone) depth = y - top - edgeZone;
    else if (y > bottom - edgeZone) depth = y - bottom + edgeZone;
    if (depth === 0) return 0;
    if (guard && (Math.abs(drawn) < 4 || (depth < 0) !== (drawn < 0))) return 0;
    var target = Math.min(edgeMaxSpeed, edgeMinSpeed + depth * depth / edgeSpeedCurve);
    var speed = (v < 0) === (depth < 0) ? Math.abs(v) : 0;
    return (depth < 0 ? -1 : 1) * Math.min(target, speed + edgeAcceleration * dt);
}
