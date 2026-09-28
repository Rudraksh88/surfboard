//@ pragma UseQApplication
//@ pragma RespectSystemStyle
import QtQuick
import QtTest
import Quickshell
import "surfaces"

// The host sends the stack style with an opening only when it changed. Run
// against the production shell on Wayland with SURFBOARD_STACK_HOST=1 and
// disposable folder/cache paths; closes go through host requests, so no
// keyboard focus is needed.
Scope {
    id: test
    property var stack
    property var panel
    property int step: 0
    TestResult { id: result }
    function verify(condition, message) {
        if (!condition) { console.error("FAIL:", message); Qt.exit(1); }
        return condition;
    }
    function near(value, expected) { return Math.abs(value - expected) < 0.005; }
    function open(view, style) {
        const message = {op: "open", token: "s" + step, view: view, limit: 3,
            folder: Quickshell.env("SURFBOARD_STACK_FOLDER"),
            screen: Quickshell.env("STACKS_TEST_OUTPUT") || Quickshell.screens[0].name,
            x: 800, bottom: 90};
        if (style) message.style = style;
        stack.receive(message);
    }
    function close() { stack.receive({op: "close", token: stack.token}); }
    function blurThreshold() { return result.findChild(stack, "stackBlurShape").threshold; }
    function blueSelection() {
        const c = GridStyle.selectionColor;
        return near(c.r, 6 / 255) && near(c.g, 124 / 255) && near(c.b, 226 / 255) && near(c.a, 0.9)
            && Qt.colorEqual(GridStyle.selectedTextColor, "white");
    }
    Component.onCompleted: {
        const component = Qt.createComponent("shell.qml");
        if (!verify(component.status === Component.Ready, component.errorString())) return;
        stack = component.createObject(test);
        panel = result.findChild(stack, "stackWindow");
        open("grid", {tooltip: {background_opacity: 0.61}, plate: {background_opacity: 0.55, radius: 30},
            grid: {selection_color: "#067CE2", selection_opacity: 0.9}});
    }
    Timer {
        interval: 700; running: true; repeat: true
        onTriggered: {
            switch (test.step++) {
            case 0: {
                const plate = result.findChild(test.stack, "stackGridPlate");
                if (!test.verify(test.panel.visible && test.near(PlateStyle.fillColor.a, 0.55)
                        && PlateStyle.radius === 30 && test.near(plate.fillColor.a, 0.55)
                        && test.near(test.blurThreshold(), 0.55) && test.near(TooltipStyle.fillColor.a, 0.61)
                        && test.blueSelection(),
                    "an opening's style reaches the Grid plate, its blur threshold, the tooltip and the selection")) return;
                // A light selection fill turns selected text dark.
                test.stack.applyStyle({grid: {selection_color: "#FFFFFF", selection_opacity: 1}});
                if (!test.verify(Qt.colorEqual(GridStyle.selectedTextColor, Qt.rgba(0, 0, 0, 0.85)),
                    "selected text turns dark on a light fill")) return;
                test.stack.applyStyle({grid: {selection_color: "#067CE2", selection_opacity: 0.9}});
                test.open("grid");
                break;
            }
            case 1:
                if (!test.verify(test.panel.visible && test.near(TooltipStyle.fillColor.a, 0.61)
                        && test.near(PlateStyle.fillColor.a, 0.55) && test.near(test.blurThreshold(), 0.55)
                        && test.blueSelection(),
                    "an opening without a style keeps the last one")) return;
                // This opening waits for the Grid to unmap; its style applies
                // at once, so an opening replacing it cannot drop it. Each
                // part is sent whole: the plate's radius returns to its default.
                test.open("fan", {plate: {background_opacity: 0.35}});
                test.verify(test.stack.pendingOpen !== null && test.near(PlateStyle.fillColor.a, 0.35)
                        && PlateStyle.radius === 28 && test.near(TooltipStyle.fillColor.a, 0.61)
                        && test.blueSelection(),
                    "a waiting opening's style applies on receipt, replacing only its own parts");
                break;
            case 2:
                if (!test.verify(test.panel.visible && !test.stack.grid && test.near(test.blurThreshold(), 0.61),
                    "the transferred Fan's blur threshold follows the tooltip")) return;
                test.close();
                break;
            case 3:
                if (!test.verify(!test.panel.visible, "the Fan closes")) return;
                console.log("PASS: production shell applies the host's stack style");
                Qt.quit();
            }
        }
    }
    Timer { interval: 12000; running: true; onTriggered: { console.error("FAIL: timed out"); Qt.exit(2); } }
}
