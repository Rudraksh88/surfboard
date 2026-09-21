//@ pragma UseQApplication
//@ pragma RespectSystemStyle
import QtQuick
import QtTest
import Quickshell
Scope {
    id: root
    property var stack
    property var actions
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
            if (!root.actions.interacting) { console.error("Menu did not open"); Qt.exit(3); return; }
            console.log("PASS: native menu opened over production stack");
            events.keyClick(Qt.Key_Escape, Qt.NoModifier, 0);
            outside.start();
        }
    }
    Timer {
        id: outside; interval: 350
        onTriggered: {
            if (root.actions.interacting) { console.error("Menu did not dismiss"); Qt.exit(4); return; }
            const guard = result.findChild(root.stack,"stackOutsideGuard");
            if (!guard || !guard.visible) { console.error("Outside guard not restored"); Qt.exit(5); return; }
            console.log("PASS: menu dismissed and outside guard restored");
            events.mouseClick(guard.contentItem, 10, 10, Qt.LeftButton, Qt.NoModifier, 0);
        }
    }
    Timer { interval: 6000; running: true; onTriggered: { console.error("FAIL: dismissal timed out"); Qt.exit(6); } }
}
