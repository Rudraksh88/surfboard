import QtQuick
import Quickshell
import QtTest
import "." as Stacks

// Multiple selection in the Grid (Marks.js, Marquee.qml) through QtTest mouse
// and key events with modifiers, in the headless rig: clicks with Ctrl and
// Shift, a press on the marked set, the right button, keys, Escape, the
// marquee and its autoscroll.
Scope {
    id: test
    property int activations: 0
    property int dismissals: 0
    property int drags: 0
    property int menus: 0
    property string query: ""
    // Several items: what each request carried, as item numbers.
    property var itemsOpened: []
    property var itemsMenu: []
    property var itemsDrag: []
    property var dragIcons: []
    function numbers(uris) { return JSON.stringify(uris.map(uri => Number(uri.split("/").pop()))); }
    ListModel { id: rows }
    QtObject {
        id: source
        property var model: rows
        property string folder: "/fixture"
        property string folderUri: "file:///fixture"
        property int matches: rows.count
        property int directories: 0
        property real bytes: 0
        property bool selected: true
        property bool busy: false
        property string error: ""
        property string query: ""
        signal selectionReady()
    }
    Window {
        id: window
        visible: false
        // Three columns.
        width: 560; height: 650
        Stacks.GridView {
            id: grid
            anchors.fill: parent
            source: source
            progress: 1
            onActivated: test.activations++
            onDismissed: test.dismissals++
            onFilterChanged: query => { test.query = query; filterPending = true; }
            onDragRequested: test.drags++
            onMenuRequested: test.menus++
            onItemsActivated: uris => test.itemsOpened = uris
            onItemsMenuRequested: (anchor, uris, position) => test.itemsMenu = uris
            onItemsDragRequested: (uris, icons, previews) => { test.itemsDrag = uris; test.dragIcons = icons; }
        }
    }
    TestEvent { id: events }
    TestResult { id: lookup }
    function verify(condition, message) {
        if (condition) return;
        console.error("FAIL:", message);
        Qt.exit(1);
        throw new Error(message);
    }
    function row(n) {
        return {id: "file:///fixture/" + n, uri: "file:///fixture/" + n,
            name: String(n), icon: "text-x-generic", mime: "text/plain", preview: "", directory: false,
            size: 1024 * n, app: "", app_kind: "", app_icon: ""};
    }
    function fill(numbers) {
        rows.clear();
        for (const n of numbers) rows.append(row(n));
        source.selectionReady();
    }
    // The marked items as their numbers, and whether the cells show them.
    function marked() {
        return JSON.stringify(grid.marked.map(id => Number(id.split("/").pop())));
    }
    function is(list, message) {
        verify(marked() === JSON.stringify(list), message + ": " + marked());
        const cells = viewport().contentItem.children[0].children.filter(child => child.targetY !== undefined);
        const lit = cells.filter(cell => cell.current).map(cell => Number(cell.itemId.split("/").pop())).sort((a, b) => a - b);
        verify(JSON.stringify(lit) === JSON.stringify(list.slice().sort((a, b) => a - b)),
            message + ": cells highlight " + JSON.stringify(lit));
    }
    function viewport() { return lookup.findChild(grid, "stackGridViewport"); }
    // Grid coordinates of item i's thumbnail centre, and of the empty space
    // beside its thumbnail.
    function thumb(i) {
        const v = viewport();
        return Qt.point(v.x + (i % grid.columns + 0.5) * grid.cellWidth,
                        grid.headerHeight + Math.floor(i / grid.columns) * grid.cellHeight + 56 - v.contentY);
    }
    function beside(i) {
        const p = thumb(i);
        return Qt.point(p.x - grid.cellWidth / 2 + 6, p.y);
    }
    function click(i, modifiers, button) {
        const p = thumb(i);
        events.mouseClick(grid, p.x, p.y, button || Qt.LeftButton, modifiers || Qt.NoModifier, 0);
    }
    function drag(from, to, modifiers) {
        events.mousePress(grid, from.x, from.y, Qt.LeftButton, modifiers, 0);
        events.mouseMove(grid, (from.x + to.x) / 2, (from.y + to.y) / 2, 0, Qt.LeftButton, modifiers);
        events.mouseMove(grid, to.x, to.y, 0, Qt.LeftButton, modifiers);
    }
    Component.onCompleted: {
        fill(Array.from({ length: 50 }, (_, n) => n));
        window.show();
        window.requestActivate();
        clicks.start();
    }
    Timer {
        id: clicks
        interval: 100
        onTriggered: {
            const header = lookup.findChild(grid, "stackGridHeader");
            const marquee = lookup.findChild(grid, "stackGridMarquee");
            test.verify(grid.columns === 3, "three columns");
            // Clicks far apart; the same item twice waits out the double-click
            // interval (the delay argument).
            test.click(0);
            test.is([0], "a click marks one item");
            test.click(4, Qt.ControlModifier);
            test.click(2, Qt.ControlModifier);
            test.is([0, 2, 4], "Ctrl+click adds items");
            test.verify(header.subtitle === "3 selected", "the header counts them: " + header.subtitle);
            const p = test.thumb(0);
            events.mouseClick(grid, p.x, p.y, Qt.LeftButton, Qt.ControlModifier, 1000);
            test.is([2, 4], "Ctrl+click removes one");
            test.click(1, Qt.ShiftModifier);
            test.is([0, 1, 2, 4], "Shift+click ranges from the last Ctrl+clicked item (as Dolphin, one it "
                + "unmarked too), keeping the others");
            test.click(1);
            test.click(5, Qt.ShiftModifier);
            test.is([1, 2, 3, 4, 5], "Shift+click ranges from a plain click");
            test.click(3, Qt.ShiftModifier);
            test.is([1, 2, 3], "a second Shift+click moves the range's end");
            // A press on the marked set keeps it for a drag; a click on one
            // of them leaves only it.
            const from = test.thumb(2);
            events.mousePress(grid, from.x, from.y, Qt.LeftButton, Qt.NoModifier, 1000);
            test.is([1, 2, 3], "a press on a marked item keeps the set");
            events.mouseMove(grid, from.x, from.y + 60, 0, Qt.LeftButton, Qt.NoModifier);
            events.mouseRelease(grid, from.x, from.y + 60, Qt.LeftButton, Qt.NoModifier, 0);
            test.verify(test.drags === 0 && test.numbers(test.itemsDrag) === "[1,2,3]"
                && test.dragIcons.length === 3, "it drags them all, in order: " + test.numbers(test.itemsDrag));
            test.is([1, 2, 3], "and a drag keeps the set");
            events.mouseClick(grid, from.x, from.y, Qt.LeftButton, Qt.NoModifier, 1000);
            test.is([2], "a click on a marked item leaves only it");
            // The right button keeps a marked set and replaces it from an
            // unmarked item.
            test.click(5, Qt.ShiftModifier);
            test.click(3, Qt.NoModifier, Qt.RightButton);
            test.verify(test.menus === 0 && test.numbers(test.itemsMenu) === "[2,3,4,5]",
                "a right click on a marked item asks for the set's menu: " + test.numbers(test.itemsMenu));
            test.is([2, 3, 4, 5], "and keeps the set");
            test.click(7, Qt.NoModifier, Qt.RightButton);
            test.is([7], "a right click on an unmarked item marks only it");
            test.verify(test.menus === 1, "and asks for its own menu");
            // Two quick Ctrl+clicks toggle twice and open nothing.
            const q = test.thumb(6);
            events.mouseDoubleClickSequence(grid, q.x, q.y, Qt.LeftButton, Qt.ControlModifier, 1000);
            test.verify(test.activations === 0, "a Ctrl double click opens nothing");
            test.is([7], "and toggles the item back");
            // Empty space: a plain click clears; Ctrl and Shift keep.
            test.click(1, Qt.ControlModifier);
            const gap = test.beside(4);
            events.mouseClick(grid, gap.x, gap.y, Qt.LeftButton, Qt.ControlModifier, 0);
            test.is([1, 7], "a Ctrl click on empty space keeps the marks");
            events.mouseClick(grid, gap.x, gap.y, Qt.LeftButton, Qt.NoModifier, 1000);
            test.is([], "a plain click on empty space clears them");
            test.click(1); test.click(2, Qt.ControlModifier);
            events.mouseClick(grid, 10, 45, Qt.LeftButton, Qt.NoModifier, 0);
            test.is([], "so does a click on the header's empty space");
            test.verify(header.subtitle === "50 items", "the subtitle returns: " + header.subtitle);
            // The marquee: from the empty space beside item 0 across the
            // thumbnails of 0 and 1 (not 3's, below).
            let a = test.beside(0), b = test.thumb(1);
            test.drag(a, Qt.point(b.x, b.y + 20), Qt.NoModifier);
            test.verify(marquee.dragging, "the marquee shows while dragged");
            test.is([0, 1], "the marquee marks the thumbnails it touches");
            const box = lookup.findChild(grid, "stackGridMarqueeBox");
            test.verify(box.visible && box.opacity === 1, "drawn at full strength");
            events.mouseRelease(grid, b.x, b.y + 20, Qt.LeftButton, Qt.NoModifier, 0);
            test.verify(!marquee.dragging && box.visible, "and on release starts to fade");
            test.is([0, 1], "keeping the marks");
            // Over the label rows of 1 and 2 only.
            a = test.beside(1); b = test.thumb(2);
            test.drag(Qt.point(a.x, a.y + 75), Qt.point(b.x, b.y + 85), Qt.ControlModifier);
            test.is([0, 2], "Ctrl+marquee toggles what it touches, labels included");
            events.mouseRelease(grid, b.x, b.y + 85, Qt.LeftButton, Qt.ControlModifier, 0);
            a = test.beside(3); b = test.thumb(3);
            test.drag(a, Qt.point(b.x, b.y + 10), Qt.ShiftModifier);
            test.is([0, 2, 3], "Shift+marquee adds");
            events.mouseRelease(grid, b.x, b.y + 10, Qt.LeftButton, Qt.ShiftModifier, 0);
            a = test.beside(4); b = test.thumb(4);
            test.drag(a, Qt.point(b.x, b.y + 10), Qt.NoModifier);
            test.is([4], "a plain marquee replaces");
            events.mouseRelease(grid, b.x, b.y + 10, Qt.LeftButton, Qt.NoModifier, 0);
            // A marquee above the body's top stops at its edge.
            a = test.beside(4);
            test.drag(a, Qt.point(a.x + 40, 10), Qt.NoModifier);
            test.verify(marquee.band.top === viewport().contentY, "the marquee stops at the rows' top edge");
            events.mouseRelease(grid, a.x + 40, 10, Qt.LeftButton, Qt.NoModifier, 0);
            keys.start();
        }
    }
    Timer {
        id: keys
        interval: 100
        onTriggered: {
            grid.forceActiveFocus();
            test.click(0);
            test.verify(events.keyClick(Qt.Key_Right, Qt.ShiftModifier, 0), "keyboard delivery");
            events.keyClick(Qt.Key_Right, Qt.ShiftModifier, 0);
            test.is([0, 1, 2], "Shift+Right extends the range");
            events.keyClick(Qt.Key_Down, Qt.ShiftModifier, 0);
            test.is([0, 1, 2, 3, 4, 5], "Shift+Down extends it a row");
            events.keyClick(Qt.Key_Left, Qt.NoModifier, 0);
            test.is([4], "a plain arrow marks one");
            events.keyClick(Qt.Key_Home, Qt.ShiftModifier, 0);
            test.is([0, 1, 2, 3, 4], "Shift+Home ranges to the first");
            events.keyClick(Qt.Key_Return, Qt.NoModifier, 0);
            test.verify(test.activations === 0 && test.numbers(test.itemsOpened) === "[0,1,2,3,4]",
                "Enter opens every marked item: " + test.numbers(test.itemsOpened));
            events.keyClick(Qt.Key_A, Qt.ControlModifier, 0);
            test.verify(grid.marked.length === 50 && test.query === "", "Ctrl+A marks everything without typing");
            events.keyClick(Qt.Key_Escape, Qt.NoModifier, 0);
            test.verify(grid.marked.length === 0 && test.dismissals === 0, "Escape clears several first");
            events.keyClick(Qt.Key_Escape, Qt.NoModifier, 0);
            test.verify(test.dismissals === 1, "then dismisses");
            test.click(3);
            events.keyClick(Qt.Key_Return, Qt.NoModifier, 0);
            test.verify(test.activations === 1, "Enter opens a single item");
            // In the search field: Escape clears the marks, then the text.
            test.click(5, Qt.ControlModifier);
            events.keyClickChar("q", Qt.NoModifier, 0);
            const actions = lookup.findChild(grid, "stackGridActions");
            test.verify(actions.inputFocused && test.query === "q", "typing opens the field");
            events.keyClick(Qt.Key_Escape, Qt.NoModifier, 0);
            test.verify(grid.marked.length === 0 && actions.text === "q", "Escape in the field clears the marks first");
            events.keyClick(Qt.Key_Escape, Qt.NoModifier, 0);
            test.verify(actions.text === "" && test.dismissals === 1, "then the text");
            grid.filterPending = false;
            // Search results that drop marked items drop them from the marks.
            grid.forceActiveFocus();
            test.click(1); test.click(4, Qt.ShiftModifier);
            test.fill([4, 9, 2]);
            test.is([4, 2], "items a search hides leave the selection");
            test.fill(Array.from({ length: 50 }, (_, n) => n));
            test.is([2, 4], "and do not come back");
            grid.resetSession();
            test.is([], "a new opening clears the marks");
            autoscroll.start();
        }
    }
    // Dragged past the bottom edge and held, the marquee scrolls the rows and
    // reaches the ones it uncovers.
    Timer {
        id: autoscroll
        property int stage: 0
        interval: stage === 1 ? 1200 : stage === 2 ? 400 : 100
        onTriggered: {
            const marquee = lookup.findChild(grid, "stackGridMarquee");
            const v = test.viewport();
            if (stage === 0) {
                const a = test.beside(0);
                test.drag(a, Qt.point(a.x + 300, window.height - 3), Qt.NoModifier);
                test.verify(marquee.dragging && v.contentY === 0, "a marquee drawn down to the edge");
            } else if (stage === 1) {
                const last = Number(grid.marked[grid.marked.length - 1].split("/").pop());
                const visible = Math.ceil((v.contentY + v.bodyHeight) / grid.cellHeight) * grid.columns;
                test.verify(v.contentY > grid.cellHeight && last >= 9 && last < visible,
                    "autoscroll uncovers rows and marks them (contentY " + v.contentY + ", last " + last + ")");
                console.log("autoscroll: contentY", v.contentY, "last marked", last, "of", grid.marked.length);
                events.mouseRelease(grid, 0, 0, Qt.LeftButton, Qt.NoModifier, 0);
                const at = v.contentY;
                const box = lookup.findChild(grid, "stackGridMarqueeBox");
                test.verify(!marquee.dragging && box.visible && box.opacity > 0, "release ends it, fading");
                test.verify(Math.abs(at * window.devicePixelRatio - Math.round(at * window.devicePixelRatio)) < 0.01,
                    "and leaves the rows on the device grid (" + at + ")");
            } else {
                const box = lookup.findChild(grid, "stackGridMarqueeBox");
                test.verify(!box.visible && box.opacity === 0, "the fade ends hidden (" + box.opacity + ")");
                console.log("PASS: Grid multiple selection: clicks, keys, Escape, marquee and autoscroll");
                Qt.quit();
                return;
            }
            stage++;
            restart();
        }
    }
    Timer { interval: 20000; running: true; onTriggered: Qt.exit(2) }
}
