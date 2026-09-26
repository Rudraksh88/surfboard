import QtQuick
import QtTest
import Quickshell
import "surfaces"

// GlassBlob against the painter it reproduces: a TooltipSurface capsule and a
// GlassBlob capsule of the same size on an opaque backdrop, grabbed at the
// window's scale and compared pixel by pixel; then the split pair (two
// capsules, no blend) against two TooltipSurface capsules. Needs a GPU
// (ShaderEffect): run under Wayland, e.g. the headless KWin rig at 1.5.
//   QML_IMPORT_PATH=build/stacks-native quickshell --path stacks/ui/GlassBlobTest.qml
Scope {
    id: test
    // Tolerances in 8-bit channel steps. Cairo rounds colours through 16 bits
    // (a uniform ±1 over the fill, most of the mean) and rasterises its light
    // bands on a 1x map; the shader evaluates both analytically, so a few
    // edge pixels on the capsule ends differ by up to about 12.
    readonly property real meanTolerance: 1.0
    readonly property int maxTolerance: 16
    TestResult { id: lookup }
    property bool failed: false
    function fail(message) { console.error("FAIL:", message); failed = true; Qt.exit(1); }
    Window {
        id: window
        visible: true
        width: 420; height: 140
        color: "#6e8028"
        TooltipBubble {
            id: painted
            x: 10; y: 10; width: 100; height: 44
            radius: 32
        }
        GlassBlob {
            id: shaded
            x: 150; y: 10; width: 100; height: 44
        }
        Item {
            id: paintedPair
            x: 10; y: 70; width: 190; height: 44
            TooltipBubble { width: 44; height: 44; radius: 32 }
            TooltipBubble { x: 52; width: 138; height: 44; radius: 32 }
        }
        GlassBlob {
            id: shadedPair
            x: 220; y: 70; width: 190; height: 44
            first: Qt.rect(0, 0, 44, 44)
            second: Qt.rect(52, 0, 138, 44)
        }
    }
    function compare(a, b, label) {
        if (a.width !== b.width || a.height !== b.height) { fail(label + ": sizes differ"); return; }
        let sum = 0, worst = 0, count = 0;
        for (let y = 0; y < a.height; y++) {
            for (let x = 0; x < a.width; x++) {
                for (const channel of ["red", "green", "blue"]) {
                    const diff = Math.abs(a[channel](x, y) - b[channel](x, y));
                    sum += diff; worst = Math.max(worst, diff); count++;
                }
            }
        }
        const mean = sum / count;
        const dump = Quickshell.env("GLASSBLOB_DUMP");
        if (dump) { a.save(dump + "/" + label.replace(" ", "-") + "-painted.png"); b.save(dump + "/" + label.replace(" ", "-") + "-shaded.png"); }
        console.log(label + ": mean", mean.toFixed(3), "max", worst, "over", a.width + "x" + a.height, "px");
        if (mean > meanTolerance || worst > maxTolerance) fail(label + " differs from the painter");
    }
    Timer {
        interval: 800; running: true
        onTriggered: {
            test.compare(lookup.grabImage(painted), lookup.grabImage(shaded), "capsule");
            test.compare(lookup.grabImage(paintedPair), lookup.grabImage(shadedPair), "split pair");
            if (test.failed) return;
            console.log("PASS: GlassBlob matches the tooltip painter");
            Qt.quit();
        }
    }
    Timer { interval: 8000; running: true; onTriggered: test.fail("timed out") }
}
