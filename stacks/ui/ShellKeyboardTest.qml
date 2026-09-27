//@ pragma UseQApplication
//@ pragma RespectSystemStyle
import QtQuick
import QtTest
import Quickshell

// Run against the production shell on Wayland with SURFBOARD_STACK_HOST=1
// and stdin held open. All folder/cache paths must point at disposable fixtures.
Scope {
    id: test
    property var stack
    property var panel
    property var content
    property int step: 0
    TestResult { id: result }
    TestEvent { id: events }
    function verify(condition, message) {
        if (!condition) { console.error("FAIL:", message); Qt.exit(1); }
        return condition;
    }
    function open(view, missing) {
        stack.receive({op: "open", token: String(step), view: view, limit: 3,
            folder: Quickshell.env("SURFBOARD_STACK_FOLDER") + (missing ? "/missing" : ""),
            screen: Quickshell.env("STACKS_TEST_OUTPUT") || Quickshell.screens[0].name,
            x: 800, bottom: 90});
    }
    function pressEscape() { events.keyClick(Qt.Key_Escape, Qt.NoModifier, 0); }
    Component.onCompleted: {
        const component = Qt.createComponent("shell.qml");
        if (!verify(component.status === Component.Ready, component.errorString())) return;
        stack = component.createObject(test);
        panel = result.findChild(stack, "stackWindow");
        content = result.findChild(stack, "stackContent");
        open("fan", false);
    }
    Timer {
        interval: 700; running: true; repeat: true
        onTriggered: {
            switch (test.step++) {
            case 0:
            case 2:
            case 6:
            case 9:
                if (!test.verify(test.panel.visible && test.content.activeFocus,
                    "Fan takes keyboard focus on first open, reopen, Grid transfer and error")) return;
                test.pressEscape();
                test.verify(test.stack.closing, "Escape starts Fan dismissal");
                break;
            case 1:
                if (!test.verify(!test.panel.visible, "Fan Escape unmaps the surface")) return;
                test.open("fan", false);
                break;
            case 3:
                if (!test.verify(!test.panel.visible, "reopened Fan dismisses")) return;
                test.open("grid", false);
                break;
            case 4: {
                // The subtitle mode comes back from the state file and a new
                // choice is written to it (the runner checks the file).
                const grid = result.findChild(test.stack, "stackGridView");
                if (!test.verify(grid.subtitleMode === 2, "Grid restores the saved subtitle mode")) return;
                grid.subtitleModeChosen(3);
                if (!test.verify(grid.subtitleMode === 3, "a chosen subtitle mode applies")) return;
                // The pointer follows the folder tile's live centre; the
                // panel keeps its resting anchor.
                const left = test.panel.margins.left;
                if (!test.verify(grid.arrowX === test.panel.pinX - left, "the pointer opens at rest")) return;
                test.stack.receive({op: "anchor", token: test.stack.token, x: 830.5});
                if (!test.verify(grid.arrowX === 830.5 - left && test.panel.margins.left === left,
                    "an anchor moves only the pointer")) return;
                test.stack.receive({op: "anchor", token: "stale", x: 700});
                if (!test.verify(grid.arrowX === 830.5 - left, "a stale anchor is ignored")) return;
                events.keyClick(Qt.Key_A, Qt.NoModifier, 0);
                test.pressEscape();
                if (!test.verify(!test.stack.closing, "first Grid Escape clears its filter")) return;
                test.pressEscape();
                if (!test.verify(test.stack.closing, "second Grid Escape dismisses")) return;
                test.stack.receive({op: "anchor", token: test.stack.token, x: 760});
                test.verify(grid.arrowX === 830.5 - left, "a closing Grid keeps its pointer");
                break;
            }
            case 5:
                if (!test.verify(!test.panel.visible, "Grid Escape unmaps the surface")) return;
                test.open("fan", false);
                break;
            case 7:
                if (!test.verify(!test.panel.visible, "Fan after Grid dismisses")) return;
                test.open("grid", false);
                break;
            case 8:
                if (!test.verify(test.panel.visible && !test.stack.closing, "Grid opens before error transfer")) return;
                if (!test.verify(result.findChild(test.stack, "stackGridView").arrowX
                        === test.panel.pinX - test.panel.margins.left, "a new opening points at rest")) return;
                test.open("fan", true);
                break;
            case 10:
                if (!test.verify(!test.panel.visible, "error-state Fan dismisses")) return;
                test.open("grid", true);
                break;
            case 11: {
                // A missing folder's Grid still opens and explains itself.
                const message = result.findChild(test.stack, "stackGridMessage");
                if (!test.verify(test.panel.visible && message.visible && message.title === "Unavailable"
                        && message.detail === "This folder was moved or deleted.",
                    "an unlistable folder opens the Grid's Unavailable state")) return;
                // An abandoned drag leaves the stack open; a drop closes it.
                const actions = result.findChild(test.stack, "stackFileActions");
                actions.dragFinished(false);
                if (!test.verify(!test.stack.closing, "a cancelled drag keeps the stack open")) return;
                actions.dragFinished(true);
                test.verify(test.stack.closing, "a dropped file closes the stack");
                break;
            }
            case 12:
                if (!test.verify(!test.panel.visible, "a drop unmaps the surface")) return;
                console.log("PASS: production Fan/Grid keyboard focus and Escape lifecycle");
                Qt.quit();
            }
        }
    }
    Timer { interval: 15000; running: true; onTriggered: { console.error("FAIL: timed out"); Qt.exit(2); } }
}
