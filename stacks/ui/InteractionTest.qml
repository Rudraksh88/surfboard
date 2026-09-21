import QtQuick
import Quickshell
import QtTest
import "." as Stacks

// Headless behavioral checks using Quickshell's actual QML types.
Scope {
    id: test
    property int dismissals: 0
    property int activations: 0
    property string activatedUri: ""
    property string query: ""
    property int gridDismissals: 0
    property int stage: 0
    ListModel { id: rows }
    QtObject {
        id: source
        property var model: rows
        property string folder: "/fixture"
        property string folderUri: "file:///fixture"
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
            onActivated: uri => { test.activations++; test.activatedUri = uri; }
            onDismissed: test.gridDismissals++
            onFilterChanged: query => { test.query = query; filterPending = true; }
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
            name: String(n), icon: "folder", preview: ""};
    }
    Component.onCompleted: {
        for (let i = 0; i < 50; i++) rows.append(row(i));
        source.selectionReady();
        verify(grid.currentIndex === 0, "initial selection");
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
        verify(grid.currentIndex === 0, "removed selection falls back to first result");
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
            } else {
                test.verify(test.dismissals === 1, "re-enable must receive fresh focus");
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
    Timer {
        id: keyboard
        interval: 100
        onTriggered: {
            grid.forceActiveFocus();
            test.verify(events.keyClick(Qt.Key_End, Qt.NoModifier, 0), "keyboard delivery");
            test.verify(grid.currentIndex === 49, "End selects the last result");
            events.keyClick(Qt.Key_Home, Qt.NoModifier, 0);
            events.keyClick(Qt.Key_Down, Qt.NoModifier, 0);
            test.verify(grid.currentIndex === grid.columns, "Down advances a row");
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
            console.log("PASS: selection identity, filtering, focus dismissal and keyboard events");
            Qt.quit();
        }
    }
    Timer { interval: 5000; running: true; onTriggered: Qt.exit(2) }
}
