//@ pragma UseQApplication
//@ pragma RespectSystemStyle
import QtQuick
import QtTest
import Quickshell
Scope {
    id: root
    property var stack
    property var actions
    // A normal window: mapping it moves keyboard focus away from the stack, as
    // clicking another application does. Real outside presses are not consumed;
    // this test only covers the focus-loss half of dismissal.
    FloatingWindow {
        id: outsideWindow
        visible: false
        implicitWidth: 220; implicitHeight: 100
        color: "#303038"
    }
    TestResult { id: result }
    TestEvent { id: events }
    Component.onCompleted: {
        const component = Qt.createComponent("shell.qml");
        if (component.status !== Component.Ready) { console.error(component.errorString()); Qt.exit(1); return; }
        stack = component.createObject(root);
    }
    Timer {
        interval: 1000; running: true
        onTriggered: {
            root.actions = result.findChild(root.stack,"stackFileActions");
            const content = result.findChild(root.stack,"stackContent");
            if (!root.actions || !content) { console.error("Missing stack test objects"); Qt.exit(2); return; }
            const y = Quickshell.env("SURFBOARD_STACK_TEST_BOTTOM") ? content.height-20 : 120;
            root.actions.showMenu(content, "file://" + Quickshell.env("SURFBOARD_STACK_FOLDER") + "/one.txt", Qt.point(100,y));
            closeMenu.start();
        }
    }
    Timer {
        id: closeMenu; interval: 800
        onTriggered: {
            if (!root.actions.interacting) {
                // Wayland popups need a recent input serial. The removed fullscreen
                // guard supplied one incidentally; real use has the right-click's.
                console.error("Menu did not open: park the pointer where the stack maps so it receives an input serial");
                Qt.exit(3); return;
            }
            console.log("PASS: native menu opened over production stack");
            events.keyClick(Qt.Key_Escape, Qt.NoModifier, 0);
            outside.start();
        }
    }
    Timer {
        id: outside; interval: 350
        onTriggered: {
            if (root.actions.interacting) { console.error("Menu did not dismiss"); Qt.exit(4); return; }
            const panel = result.findChild(root.stack,"stackWindow");
            if (!panel.visible || root.stack.closing || result.findChild(root.stack,"stackOutsideGuard")) {
                console.error("Stack did not survive menu dismissal without an input guard"); Qt.exit(5); return;
            }
            console.log("PASS: menu dismissed, stack stays open, no fullscreen guard");
            // Success is the stack's own terminal-frame exit (finished -> quit).
            outsideWindow.visible = true;
        }
    }
    Timer { interval: 6000; running: true; onTriggered: { console.error("FAIL: dismissal timed out"); Qt.exit(6); } }
}
