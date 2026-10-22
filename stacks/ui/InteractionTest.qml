import QtQuick
import Quickshell
import QtTest
import "." as Stacks
import "surfaces" as Surfaces

// Headless behavioral checks using Quickshell's actual QML types.
Scope {
    id: test
    property int dismissals: 0
    property int activations: 0
    property string activatedUri: ""
    property string query: ""
    property int gridDismissals: 0
    property string pointerUri: ""
    property int pointerDrags: 0
    property int pointerMenus: 0
    property int pointerClicks: 0
    property int gridDrags: 0
    property int gridMenus: 0
    property int stage: 0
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
        width: 524; height: 650
        Stacks.GridView {
            id: grid
            anchors.fill: parent
            source: source
            progress: 1
            onActivated: uri => { test.activations++; test.activatedUri = uri; }
            onDismissed: test.gridDismissals++
            onFilterChanged: query => { test.query = query; filterPending = true; }
            onDragRequested: (uri, icon, preview) => test.gridDrags++
            onMenuRequested: (anchor, uri, position) => test.gridMenus++
        }
        Stacks.GridHeader {
            id: header
            width: 400; height: 90
            folder: Quickshell.env("HOME") + "/Downloads"
            shown: 50; matches: 9120; directories: 170; bytes: 5 * 1024 * 1024 * 1024
            ready: true
        }
        Surfaces.TooltipLabel {
            id: pill
            y: 200
            text: "packaging"
        }
        Surfaces.GridLabel {
            id: label
            width: 166
            name: "Screenshot_20260927_101112_long_capture.png"
            bytes: 1258291
            kind: "Plain text document"
        }
        FilePointer {
            id: pointer
            visible: false
            width: 150; height: 150
            uri: "file:///fixture/original"
            onActivated: uri => { test.pointerUri = uri; test.pointerClicks++; }
            onDragRequested: (uri, icon) => { test.pointerUri = uri; test.pointerDrags++; }
            onMenuRequested: (anchor, uri, position) => { test.pointerUri = uri; test.pointerMenus++; }
        }
    }
    FocusDismissal {
        id: guard
        onDismissed: test.dismissals++
    }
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
    Component.onCompleted: {
        verify(header.title === "Downloads", "header title is the folder name");
        const subtitles = [];
        for (let mode = 0; mode < header.modes.length; mode++) { header.mode = mode; subtitles.push(header.subtitle); }
        verify(JSON.stringify(subtitles) === JSON.stringify(["Showing 50 of 9120 items", "8950 files, 170 folders",
            "5.0 GiB in 8950 files", "~/Downloads"]), "header subtitle modes: " + JSON.stringify(subtitles));
        header.mode = 0; header.shown = 1; header.matches = 1; header.directories = 0;
        verify(header.subtitle === "1 item", "a single item is not plural");
        header.ready = false; header.query = "flash";
        verify(header.subtitle === "Search Results for ‘flash’" && !header.searchCounted,
            "a pending first search shows no count and is not reported empty");
        header.matches = 10; header.ready = true;
        verify(header.subtitle === "Search Results for ‘flash’" && header.searchCounted, "search results and count");
        header.ready = false; header.query = "flashp";
        verify(header.searchCounted && header.subtitleKind === "results", "typing keeps the count and the subtitle kind");
        header.matches = 0; header.ready = true;
        verify(header.subtitle === "No results for ‘flashp’", "empty search subtitle");
        header.ready = false; header.query = "flashph";
        verify(header.subtitle === "No results for ‘flashph’", "typing keeps no-results until results arrive");
        header.query = ""; header.matches = 1; header.ready = true;
        verify(!header.searchCounted && header.subtitle === "1 item", "clearing the search restores the mode subtitle");
        // The selection fill hugs each row: rows are measured in the fonts
        // they are drawn with (a label's own FontMetrics once measured them
        // in the default UI font).
        const drawn = label.children.filter(child => child.text !== undefined);
        verify(label.rows.length === 4 && label.rows.every(row => drawn.some(text => text.text === row.text
            && Math.abs(text.contentWidth - row.width) < 0.5)), "label rows are measured as drawn: "
            + JSON.stringify(label.rows.map(row => [row.text, row.width]))
            + JSON.stringify(drawn.map(text => [text.text, text.contentWidth])));
        for (let i = 0; i < 50; i++) rows.append(row(i));
        source.selectionReady();
        verify(grid.currentIndex === -1, "a fresh opening selects nothing");
        grid.moveSelection(1);
        verify(grid.currentIndex === 0, "the first arrow key selects the first item");
        grid.currentId = "";
        grid.moveSelection(-grid.columns);
        verify(grid.currentIndex === 0, "so does Up");
        grid.currentId = "";
        grid.moveSelection(100);
        verify(grid.currentIndex === 49, "End with nothing selected selects the last item");
        grid.moveSelection(100);
        verify(grid.currentIndex === 49, "navigation clamps at last item");
        grid.filterPending = true;
        grid.activateSelection();
        verify(activations === 0, "debounced filtering cannot activate old results");
        rows.clear();
        rows.append(row(7)); rows.append(row(49)); rows.append(row(2));
        source.selectionReady();
        grid.filterPending = false;
        verify(grid.currentIndex === 1, "selection follows identity after reorder");
        grid.activateSelection();
        verify(activatedUri === "file:///fixture/49", "activation uses retained identity");
        rows.clear(); rows.append(row(8));
        source.selectionReady();
        verify(grid.currentIndex === -1, "a removed selection leaves nothing selected outside a search");
        grid.moveSelection(-100);
        grid.activateSelection();
        verify(activatedUri === "file:///fixture/8", "replacement activation is valid");
        rows.clear(); source.selectionReady(); grid.activateSelection();
        verify(grid.currentIndex === -1 && activations === 2, "empty selection is inert");
        guard.enabled = true;
        step.start();
    }
    Timer {
        id: step
        interval: 10
        onTriggered: {
            if (test.stage === 0) {
                test.verify(test.dismissals === 0, "startup without focus stays open");
                guard.active = true; guard.active = false; guard.active = true;
            } else if (test.stage === 1) {
                test.verify(test.dismissals === 0, "transient loss/regain stays open");
                guard.active = false;
            } else if (test.stage === 2) {
                test.verify(test.dismissals === 1, "focus loss dismisses once");
                guard.active = true; guard.active = false; guard.enabled = false;
            } else if (test.stage === 3) {
                test.verify(test.dismissals === 1, "disabling cancels queued dismissal");
                guard.enabled = true;
            } else if (test.stage === 4) {
                test.verify(test.dismissals === 1, "re-enable must receive fresh focus");
                guard.active = true;
                guard.suspended = true;
                guard.active = false;
            } else if (test.stage === 5) {
                test.verify(test.dismissals === 1, "native interaction suspends focus loss");
                guard.suspended = false;
            } else {
                test.verify(test.dismissals === 2, "resume handles focus lost during native interaction");
                for (let i = 0; i < 50; i++) rows.append(test.row(i));
                source.selectionReady();
                window.show();
                window.requestActivate();
                keyboard.start();
                return;
            }
            test.stage++;
            restart();
        }
    }
    TestEvent { id: events }
    TestResult { id: lookup }
    Timer {
        id: keyboard
        interval: 100
        onTriggered: {
            grid.forceActiveFocus();
            test.verify(events.keyClick(Qt.Key_End, Qt.NoModifier, 0), "keyboard delivery");
            test.verify(grid.currentIndex === 49, "End selects the last result");
            const viewport = lookup.findChild(grid, "stackGridViewport");
            test.verify(viewport.contentY > 0, "End reveals the selected row");
            events.keyClick(Qt.Key_Home, Qt.NoModifier, 0);
            events.keyClick(Qt.Key_Down, Qt.NoModifier, 0);
            test.verify(grid.currentIndex === grid.columns, "Down advances a row");
            const beforeDragY = viewport.contentY;
            // The first cell's thumbnail; columns centre in the window.
            const cellX = viewport.x + grid.cellWidth / 2;
            events.mousePress(grid, cellX, 124, Qt.LeftButton, Qt.NoModifier, 0);
            events.mouseMove(grid, cellX, 184, 0, Qt.LeftButton, Qt.NoModifier);
            events.mouseRelease(grid, cellX, 184, Qt.LeftButton, Qt.NoModifier, 0);
            test.verify(test.gridDrags === 1 && test.activations === 2, "vertical Grid gesture drags a file without clicking");
            test.verify(viewport.contentY === beforeDragY, "Flickable does not steal the file drag");
            events.keyClickChar("A", Qt.ShiftModifier, 0);
            test.verify(test.query === "A", "Shift typing starts an uppercase filter");
            events.keyClick(Qt.Key_Return, Qt.NoModifier, 0);
            test.verify(test.activations === 2, "Enter waits for filtered selection");
            rows.clear(); rows.append(test.row(42)); source.selectionReady();
            grid.filterPending = false;
            events.keyClick(Qt.Key_Return, Qt.NoModifier, 0);
            test.verify(test.activatedUri === "file:///fixture/42", "Enter works from filter input");
            events.keyClick(Qt.Key_Escape, Qt.NoModifier, 0);
            test.verify(test.query === "" && test.gridDismissals === 0, "first Escape clears filter");
            events.keyClick(Qt.Key_Escape, Qt.NoModifier, 0);
            test.verify(test.gridDismissals === 1, "second Escape dismisses");
            grid.forceActiveFocus();
            events.keyClickChar("B", Qt.NoModifier, 0);
            test.verify(test.query === "B", "new filter is active before session reset");
            viewport.contentY = 100;
            grid.resetSession();
            test.verify(test.query === "" && grid.currentId === "" && viewport.contentY === 0,
                "new opening clears Grid filter, selection and scroll");
            grid.filterPending = false;
            grid.forceActiveFocus();
            events.keyClick(Qt.Key_Right, Qt.NoModifier, 0);
            test.verify(grid.currentIndex === 0, "Right with nothing selected selects the first item");
            grid.currentId = "";
            const actions = lookup.findChild(grid, "stackGridActions");
            test.verify(!actions.searchOpen, "a new opening starts with the search field closed");
            grid.forceActiveFocus();
            events.keyClick(Qt.Key_Tab, Qt.NoModifier, 0);
            test.verify(actions.searchOpen && actions.inputFocused, "Tab opens the search field");
            events.keyClick(Qt.Key_Down, Qt.NoModifier, 0);
            test.verify(!actions.searchOpen && grid.activeFocus, "leaving an empty field closes it");
            events.keyClick(Qt.Key_Tab, Qt.NoModifier, 0);
            const selectedBefore = grid.currentIndex;
            events.keyClick(Qt.Key_Escape, Qt.NoModifier, 0);
            test.verify(!actions.searchOpen && grid.activeFocus && test.gridDismissals === 1
                && grid.currentIndex === selectedBefore, "Escape closes an empty field without dismissing or selecting");
            events.keyClickChar("C", Qt.NoModifier, 0);
            test.verify(actions.searchOpen && test.query === "C", "typing opens the field with the text");
            events.keyClick(Qt.Key_Down, Qt.NoModifier, 0);
            test.verify(actions.searchOpen && grid.activeFocus, "a field with text stays open");
            events.keyClick(Qt.Key_Escape, Qt.NoModifier, 0);
            test.verify(!actions.searchOpen && test.query === "" && test.gridDismissals === 1,
                "Escape clears and closes the field before dismissing");
            events.mouseClick(actions, actions.width - actions.pillWidth + 22, 22, Qt.LeftButton, Qt.NoModifier, 0);
            test.verify(test.activatedUri === "file:///fixture", "the folder button opens the folder");
            events.mouseClick(actions, actions.width - 29, 22, Qt.LeftButton, Qt.NoModifier, 0);
            test.verify(actions.searchOpen && actions.inputFocused, "the search button opens the field");
            grid.resetSession();
            grid.visible = false;
            pointer.visible = true;
            events.mousePress(pointer, 20, 20, Qt.LeftButton, Qt.NoModifier, 0);
            pointer.uri = "file:///fixture/replacement";
            events.mouseRelease(pointer, 20, 20, Qt.LeftButton, Qt.NoModifier, 0);
            test.verify(test.pointerUri === "file:///fixture/original", "click captures identity at press");
            events.mouseClick(pointer, 20, 20, Qt.RightButton, Qt.NoModifier, 0);
            test.verify(test.pointerMenus === 1 && test.pointerUri === pointer.uri, "right click requests native menu");
            events.mousePress(pointer, 20, 20, Qt.LeftButton, Qt.NoModifier, 0);
            events.mouseMove(pointer, 100, 100, 0, Qt.LeftButton, Qt.NoModifier);
            events.mouseRelease(pointer, 100, 100, Qt.LeftButton, Qt.NoModifier, 0);
            test.verify(test.pointerDrags === 1 && test.pointerClicks === 1, "drag crosses threshold once without a click");
            // The split runs on the frame clock and settles exactly.
            grid.visible = true;
            const split = lookup.findChild(grid, "stackGridActions");
            split.openSearch();
            test.verify(split.moving, "opening the field starts the split motion");
            settle.split = split;
            settle.start();
        }
    }
    Timer {
        id: settle
        property var split
        interval: 2500
        onTriggered: {
            const shape = split.shape;
            test.verify(!split.moving && shape.folder.x === 0 && shape.field.x === split.width - split.fieldWidth
                && shape.bridge.radius === 0, "the split settles on the open shape");
            scrolling.start();
        }
    }
    Component {
        id: stripes
        Row {
            objectName: "stripes"
            Repeater {
                model: 13
                Rectangle { required property int index; width: 16; height: 100; color: index % 2 ? "transparent" : "black" }
            }
        }
    }
    // Horizontal detail that a grabbed image adds to a base grab in a region
    // (logical rectangle, images at the window's scale): summed squared
    // differences between neighbouring pixels in a row, which fall as
    // vertical edges blur.
    function detail(image, base, scale, x0, y0, x1, y1) {
        let sum = 0;
        const at = (channel, x, y) => image[channel](x, y) - base[channel](x, y);
        for (let y = Math.round(y0 * scale); y < Math.round(y1 * scale); y++)
            for (let x = Math.round(x0 * scale); x < Math.round(x1 * scale); x++)
                for (const channel of ["red", "green", "blue"])
                    sum += Math.pow(at(channel, x + 1, y) - at(channel, x, y), 2);
        return sum;
    }
    // Largest channel difference between two grabs in a region.
    function difference(a, b, scale, x0, y0, x1, y1) {
        let worst = 0;
        for (let y = Math.round(y0 * scale); y < Math.round(y1 * scale); y++)
            for (let x = Math.round(x0 * scale); x < Math.round(x1 * scale); x++)
                for (const channel of ["red", "green", "blue"])
                    worst = Math.max(worst, Math.abs(a[channel](x, y) - b[channel](x, y)));
        return worst;
    }
    // Wheel scrolling runs on the frame clock: a notch eases a few lines, one
    // pushing past the top stretches above it and springs back; cells
    // scrolled under the header take no hover.
    Timer {
        id: scrolling
        property int stage: 0
        // The last stage waits for a stretched wheel band to spring back.
        interval: stage === 4 ? 1500 : 700
        onTriggered: {
            const viewport = lookup.findChild(grid, "stackGridViewport");
            // The first row's first and last cells.
            const column = grid.columns - 1;
            const firstX = viewport.x + grid.cellWidth / 2;
            const lastX = viewport.x + (column + 0.5) * grid.cellWidth;
            if (stage === 0) {
                grid.resetSession();
                rows.clear();
                for (let i = 0; i < 50; i++) rows.append(test.row(i));
                source.selectionReady();
                grid.filterPending = false;
                const backdrop = lookup.findChild(grid, "stackGridBackdrop");
                test.verify(!backdrop.active && !backdrop.texture.live, "the pill's backdrop rests while nothing is scrolled");
                events.mouseWheel(grid, firstX, 300, Qt.NoButton, Qt.NoModifier, 0, -120, 0);
                test.verify(viewport.moving, "a wheel notch starts the scroll motion");
            } else if (stage === 1) {
                test.verify(!viewport.moving && viewport.contentY === Qt.styleHints.wheelScrollLines * 24,
                    "a wheel notch scrolls a few lines and settles (" + viewport.contentY + ")");
                // Rows under the header: the pill's backdrop runs, its area on
                // the device grid around the pill's silhouette.
                const backdrop = lookup.findChild(grid, "stackGridBackdrop");
                const actions = lookup.findChild(grid, "stackGridActions");
                const dpr = window.devicePixelRatio;
                const whole = v => Math.abs(v * dpr - Math.round(v * dpr)) < 0.01;
                const area = backdrop.area, glass = backdrop.glass, extent = actions.silhouetteExtent;
                test.verify(backdrop.active && backdrop.texture.live && whole(viewport.x) && whole(area.x)
                    && whole(area.y) && whole(area.width) && whole(area.height)
                    && area.x <= glass.x + extent.x && area.y <= glass.y + extent.y
                    && area.x + area.width >= glass.x + extent.x + extent.width
                    && area.y + area.height >= glass.y + extent.y + extent.height,
                    "scrolled rows turn the pill's backdrop on, around its silhouette (" + [area, glass, extent] + ")");
                // Stripes scrolled under the open field (16 px bars, black and
                // clear), from above it to below it.
                stripes.createObject(viewport.contentItem, { x: 160, y: viewport.contentY + 10 });
                actions.openSearch();
            } else if (stage === 2) {
                // Under the field, where the strip alone leaves the stripes
                // plain (about ±40 levels), the backdrop all but erases them
                // (±5; both against a grab with nothing under the field, which
                // takes out the glass); just below the field, still over the
                // stripes, nothing changes.
                const backdrop = lookup.findChild(grid, "stackGridBackdrop");
                const actions = lookup.findChild(grid, "stackGridActions");
                // Once the field's split has settled.
                if (actions.moving) { restart(); return; }
                const scrolled = viewport.contentY;
                // Columns right of the placeholder (its glyphs scale what
                // shows through them) and clear of the pattern's blurred end.
                const left = actions.x + actions.width - actions.fieldWidth + 100;
                const right = viewport.x + 160 + 13 * 16 - 36;
                const bottom = actions.y + actions.height;
                viewport.scrollTo(0);
                const base = lookup.grabImage(grid);
                const scale = base.width / grid.width;
                viewport.scrollTo(scrolled);
                const on = lookup.grabImage(grid);
                backdrop.active = false;
                const off = lookup.grabImage(grid);
                backdrop.active = Qt.binding(() => viewport.contentY > 0);
                const inside = [test.detail(on, base, scale, left, actions.y + 8, right, bottom - 8),
                                test.detail(off, base, scale, left, actions.y + 8, right, bottom - 8)];
                const below = test.difference(on, off, scale, left, bottom + 3, right, bottom + 18);
                test.verify(inside[0] < inside[1] * 0.3 && below <= 1,
                    "the backdrop blurs under the pill's silhouette only (detail " + inside
                        + ", below " + below + ")");
                viewport.contentItem.children.filter(child => child.objectName === "stripes").forEach(child => child.destroy());
                grid.forceActiveFocus();
            } else if (stage === 3) {
                // The last column's first cell now reaches up under the header;
                // its thumbnail shows below it at y 110.
                const current = grid.currentIndex;
                const lastCell = viewport.contentItem.children[0].children.find(child => child.index === column);
                events.mouseMove(grid, lastX, 80, 0, Qt.NoButton, Qt.NoModifier);
                test.verify(!lastCell.hovered && current !== column, "cells under the header take no hover");
                events.mouseMove(grid, lastX, 110, 0, Qt.NoButton, Qt.NoModifier);
                test.verify(lastCell.hovered && grid.currentIndex === current, "hover highlights a cell without selecting it");
                // A click selects without opening, a double click opens, a
                // right click selects and asks for the menu, and a press on
                // empty space (beside the thumbnail) deselects and closes an
                // empty search field. Delays keep the clicks apart.
                const opened = test.activations;
                events.mouseClick(grid, lastX, 110, Qt.LeftButton, Qt.NoModifier, 1000);
                test.verify(grid.currentIndex === column && test.activations === opened, "a click selects without opening");
                events.mouseDoubleClickSequence(grid, lastX, 110, Qt.LeftButton, Qt.NoModifier, 1000);
                test.verify(test.activations === opened + 1 && test.activatedUri === rows.get(column).uri,
                    "a double click opens");
                events.mouseClick(grid, firstX, 110, Qt.RightButton, Qt.NoModifier, 1000);
                test.verify(grid.currentIndex === 0 && test.gridMenus === 1, "a right click selects and asks for the menu");
                const searchActions = lookup.findChild(grid, "stackGridActions");
                searchActions.openSearch();
                events.mouseClick(grid, viewport.x + column * grid.cellWidth + 5, 110, Qt.LeftButton, Qt.NoModifier, 1000);
                test.verify(grid.currentIndex === -1 && !searchActions.searchOpen && grid.activeFocus,
                    "empty space deselects and closes an empty search field (" + [grid.currentIndex,
                        searchActions.searchOpen, grid.activeFocus] + ")");
                // Closing while scrolled, cells still gather at the pointer on
                // the visible body's bottom edge.
                grid.progress = 0;
                const bottom = viewport.y + grid.headerHeight + viewport.bodyHeight;
                const cells = viewport.contentItem.children[0].children.filter(child => child.targetY !== undefined);
                test.verify(cells.length > 0 && cells.every(cell => {
                    const centre = cell.mapToItem(grid, cell.width / 2, cell.height / 2);
                    return Math.abs(centre.x - grid.arrowX) < 0.5 && Math.abs(centre.y - bottom) < 0.5;
                }), "scrolled cells collapse to the pointer at the body's bottom edge");
                grid.progress = 1;
                // A folder it cannot list shows the Unavailable state, centred
                // in the whole Grid (header included), until the error clears.
                const message = lookup.findChild(grid, "stackGridMessage");
                source.error = "This folder was moved or deleted.";
                const middle = message.mapToItem(grid, message.width / 2, message.height / 2);
                test.verify(message.visible && message.warning && message.title === "Unavailable"
                    && message.detail === source.error && Math.abs(middle.x - grid.width / 2) < 1
                    && Math.abs(middle.y - (viewport.y + (grid.headerHeight + viewport.bodyHeight) / 2)) < 1,
                    "an unlistable folder shows its reason, centred in the Grid");
                source.error = "";
                test.verify(!message.visible, "the Unavailable state clears with the error");
                // Snapping uses the window's device pixel ratio (1.5 in the
                // rig), not the output's integer scale (2): thumbnail boxes and
                // pills land on whole device pixels.
                const dpr = window.devicePixelRatio;
                const whole = v => Math.abs(v * dpr - Math.round(v * dpr)) < 0.01;
                const boxes = cells.map(cell => cell.children[0].mapToItem(null, 0, 0));
                test.verify(grid.dpr === dpr && pill.dpr === dpr && boxes.every(p => whole(p.x) && whole(p.y))
                    && whole(pill.width) && whole(pill.height),
                    "snapping lands on whole device pixels at " + dpr + " (grid " + grid.dpr + ")");
                // An empty folder and a search without matches say so in the
                // same place as plain subdued text, worded by the result.
                rows.clear();
                source.selectionReady();
                test.verify(message.visible && !message.warning && message.title === "This folder is empty"
                    && !message.detail, "an empty folder says so");
                source.query = "zz";
                source.selectionReady();
                test.verify(message.visible && message.title === "No matching files", "an empty search says so");
                source.query = "";
                test.verify(message.title === "No matching files", "the wording waits for the next result");
                for (let i = 0; i < 50; i++) rows.append(test.row(i));
                source.selectionReady();
                test.verify(!message.visible, "the message clears when files show");
                events.mouseWheel(grid, firstX, 300, Qt.NoButton, Qt.NoModifier, 0, 240, 0);
                lowest.value = 0;
                lowest.start();
            } else if (stage === 4) {
                lowest.stop();
                test.verify(lowest.value < -1 && !viewport.moving && viewport.contentY === 0,
                    "a notch past the top stretches above it and springs back (" + lowest.value + ")");
                console.log("PASS: selection, filtering, focus suspension, keyboard and file gestures");
                Qt.quit();
                return;
            }
            stage++;
            restart();
        }
    }
    Timer {
        id: lowest
        property real value: 0
        interval: 5; repeat: true
        onTriggered: value = Math.min(value, lookup.findChild(grid, "stackGridViewport").contentY)
    }
    Timer { interval: 20000; running: true; onTriggered: Qt.exit(2) }
}
