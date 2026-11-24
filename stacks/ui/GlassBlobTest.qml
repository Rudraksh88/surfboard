import QtQuick
import QtTest
import Quickshell
import "surfaces"
import "SplitMotion.js" as SplitMotion

// GlassBlob against the painter it reproduces: a TooltipSurface capsule and a
// GlassBlob capsule of the same size on an opaque backdrop, grabbed at the
// window's scale and compared pixel by pixel; then the split pair (two
// capsules, no blend) against two TooltipSurface capsules. Then the outline
// the shader draws through the Grid header pill's split against
// SplitMotion's JS mirror of it (see parityCases). Needs a GPU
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

    // Shader parity: GlassBlob in coverage mode at inset 0 (its 50% coverage
    // on the outline) at states of the split, placed as HeaderActions places
    // them, against SplitMotion.outlineDistance, the JS mirror the motion's
    // geometry tests run on. Per partly covered pixel, the drawn edge's
    // offset along the normal (the coverage turned back into a distance with
    // the shader's coverage()) against the mirror's, in device px: at most
    // parityTolerance, and parityMeanTolerance on average (the two agree to
    // about 0.002 px on average and 0.06 at worst; easing a cap's exponent
    // linearly instead of by smoothstep, about 0.05 px of shape, averaged
    // 0.01 to 0.04). And no pixel may differ by more than strayCoverage from
    // the coverage the mirror gives, so nothing is drawn where the mirror
    // has nothing.
    readonly property real parityTolerance: 0.1
    readonly property real parityMeanTolerance: 0.006
    readonly property real strayCoverage: 0.25
    readonly property var parityCases: buildParityCases()
    function parityGeometry(caps) {
        const g = { width: 312, pill: 100, size: 44, field: 260 };
        if (caps) {
            g.exponent = GridStyle.pillCornerExponent;
            g.reach = GridStyle.pillCapReach;
            g.junction = GridStyle.pillCapJunctionExponent;
        } else {
            g.exponent = -1 / Math.log2(0.5 + 0.375 * 0.6073);   // the user's glass corner
        }
        return g;
    }
    function capGap(shape) {
        return shape.bridge.x2 - shape.bridge.x1 - Math.min(shape.folder.width, shape.folder.height) / 2
            - Math.min(shape.field.width, shape.field.height) / 2;
    }
    function restCase(label, open, g, wobble) {
        const s = SplitMotion.create(open, g);
        s.wobble = wobble || 0;
        return { label: label, geo: g, shape: SplitMotion.shapes(s, g) };
    }
    // The first frame at 144 Hz, opening (or closing) from rest, whose shapes
    // pass `want`.
    function frameCase(label, open, g, want) {
        const s = SplitMotion.create(!open, g);
        for (let i = 0; i < 400; i++) {
            SplitMotion.step(s, 1 / 144, open, g);
            const shape = SplitMotion.shapes(s, g);
            if (want(shape)) return { label: label, geo: g, shape: shape };
        }
        fail("parity: no frame for " + label);
        return restCase(label, open, g);
    }
    function buildParityCases() {
        const cases = [];
        for (const caps of [true, false]) {
            const g = parityGeometry(caps), name = caps ? "" : "plain ";
            cases.push(restCase(name + "rest closed", false, g));
            cases.push(frameCase(name + "fillet arcs", true, g, s => s.bridge.radius > 0 && s.melt === 0 && s.pillMerge === 0 && capGap(s) > 2));
            cases.push(frameCase(name + "arcs melting", true, g, s => s.bridge.radius > 0 && s.melt > 0.3 && s.melt < 0.7));
            cases.push(frameCase(name + "parted swell", true, g, s => s.waist < -0.5 && s.melt > 0 && s.meltRadius > 0));
            cases.push(frameCase(name + "closing touch", false, g, s => s.waist > 0 && s.melt > 0.3 && s.melt < 0.9));
            if (!caps) continue;
            cases.push(restCase("rest open", true, g));
            cases.push(frameCase("merged, leaving", true, g, s => s.pillMerge > 0.2 && s.pillMerge < 0.8));
            cases.push(frameCase("field blend X", true, g, s => s.melt === 1 && s.waist > 0.5));
            cases.push(frameCase("closing swell", false, g, s => s.waist < 0 && s.melt > 0 && s.meltRadius > 0));
            cases.push(frameCase("flat bridge", false, g, s => s.bridge.radius > 40 && s.pillMerge < 0.05 && s.melt === 0));
            cases.push(frameCase("merging home", false, g, s => s.pillMerge > 0.4 && s.pillMerge < 0.9));
            // The merged pill bouncing, the folder standing out of it
            // (folderSlack).
            cases.push(restCase("merged, folder tall", false, g, -0.5));
        }
        return cases;
    }
    // A pixel's coverage, as the shader's coverage() gives it for a straight
    // edge with these slopes (distance per device px), back to the distance
    // at its centre.
    function coverageDistance(c, major, minor) {
        const tail = Math.min(c, 1 - c);
        const x = tail >= 0.5 * minor / major ? (0.5 - tail) * major
            : 0.5 * (major + minor) - Math.sqrt(2 * major * Math.max(minor, 1e-5) * tail);
        return c < 0.5 ? x : -x;
    }
    // And the coverage for a distance, as coverage() does.
    function distanceCoverage(d, major, minor) {
        const x = Math.abs(d);
        let tail = 0;
        if (x <= 0.5 * (major - minor)) {
            tail = 0.5 - x / major;
        } else if (x < 0.5 * (major + minor)) {
            const edge = 0.5 * (major + minor) - x;
            tail = edge * edge / (2 * major * Math.max(minor, 1e-5));
        }
        return d < 0 ? 1 - tail : tail;
    }
    function checkParity(image, dpr, blob, c) {
        const g = c.geo, shape = c.shape;
        const ox = blob.x + blob.bleedX, oy = blob.y + blob.bleedY;
        const distance = (x, y) => SplitMotion.outlineDistance(shape, x, y, g);
        const h = 1e-3;
        let edges = 0, sum = 0, worst = 0, worstAt = "", stray = 0, strayAt = "";
        // Pixels whose centres lie inside the item, off its border.
        for (let y = Math.ceil(blob.y * dpr) + 1; y < Math.floor((blob.y + blob.height) * dpr) - 1; y++) {
            for (let x = Math.ceil(blob.x * dpr) + 1; x < Math.floor((blob.x + blob.width) * dpr) - 1; x++) {
                const px = (x + 0.5) / dpr - ox, py = (y + 0.5) / dpr - oy;
                const covered = image.red(x, y) / 255;
                const d = distance(px, py);
                let expected = d < 0 ? 1 : 0;
                if (Math.abs(d) < 1.5) {
                    const gx = (distance(px + h, py) - distance(px - h, py)) / (2 * h);
                    const gy = (distance(px, py + h) - distance(px, py - h)) / (2 * h);
                    const length = Math.max(Math.hypot(gx, gy), 0.05);
                    const major = Math.max(Math.abs(gx), Math.abs(gy)) / dpr, minor = Math.min(Math.abs(gx), Math.abs(gy)) / dpr;
                    expected = distanceCoverage(d, Math.max(major, 1e-5), minor);
                    if (covered > 0.05 && covered < 0.95) {
                        const error = Math.abs(coverageDistance(covered, Math.max(major, 1e-5), minor) - d) / length * dpr;
                        edges++;
                        sum += error;
                        if (error > worst) { worst = error; worstAt = px.toFixed(2) + "," + py.toFixed(2); }
                    }
                }
                if (Math.abs(covered - expected) > strayCoverage) {
                    if (!stray) strayAt = px.toFixed(2) + "," + py.toFixed(2) + " (" + covered.toFixed(2) + " for " + expected.toFixed(2) + ")";
                    stray++;
                }
            }
        }
        console.log("parity " + c.label + ": edge mean " + (sum / Math.max(edges, 1)).toFixed(4) + " max " + worst.toFixed(4)
                    + " device px at " + worstAt + " over " + edges + " edge px; " + stray + " stray"
                    + (stray ? " from " + strayAt : ""));
        if (edges < 100 || sum / edges > parityMeanTolerance || worst > parityTolerance || stray > 0) fail("parity " + c.label + ": the shader's outline differs from SplitMotion's");
    }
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
    // The touch glow (TouchGlow.js): white light added only inside the glass,
    // the most at its centre and nothing a few radii off; with glowCapsule,
    // only on that capsule. The pair as the Grid's pill draws it.
    component GlowPair: GlassBlob {
        width: 190; height: 44
        first: Qt.rect(0, 0, 44, 44)
        second: Qt.rect(52, 0, 138, 44)
        fillColor: GridStyle.pillFillColor
        cornerExponent: GridStyle.pillCornerExponent
        capReach: GridStyle.pillCapReach
        capJunctionExponent: GridStyle.pillCapJunctionExponent
        bellRim: 1
        glowRadius: 12
        glowColor: Qt.rgba(1, 1, 1, 0.12)
    }
    // One pair, lit and unlit in turn (the bell light's dither follows the
    // screen pixel, so two pairs side by side differ by a code or two).
    Window {
        id: glowWindow
        visible: true
        width: 210; height: 64
        color: "#40464e"
        GlowPair { id: glowPair; x: 10; y: 10 }
    }
    function checkGlow() {
        const added = (a, b, x, y) => {
            const dpr = a.width / 190;
            const px = Math.round(x * dpr - 0.5), py = Math.round(y * dpr - 0.5);
            return Math.max(b.red(px, py) - a.red(px, py), b.green(px, py) - a.green(px, py), b.blue(px, py) - a.blue(px, py));
        };
        const off = lookup.grabImage(glowPair);
        glowPair.glowStrength = 1;
        glowPair.glowCenter = Qt.point(22, 22);
        const on = lookup.grabImage(glowPair);
        glowPair.glowCenter = Qt.point(48, 22);
        glowPair.glowCapsule = 2;
        const on2 = lookup.grabImage(glowPair);
        // The hover's glow: alone, its share of the light; with a press's at
        // the same place, the brighter (the press's), not their sum.
        glowPair.glowCenter = Qt.point(22, 22);
        glowPair.glowCapsule = 0;
        glowPair.hoverCenter = Qt.point(22, 22);
        glowPair.hoverStrength = GridStyle.pillHoverGlow;
        const both = lookup.grabImage(glowPair);
        glowPair.glowStrength = 0;
        const hovered = lookup.grabImage(glowPair);
        const off2 = off;
        const dump = Quickshell.env("GLASSBLOB_DUMP");
        if (dump) { off.save(dump + "/glow-off.png"); on.save(dump + "/glow-on.png"); on2.save(dump + "/glow-second.png"); }
        // 0.12 of white at the centre: 31 codes, give or take the dither.
        const centre = added(off, on, 22, 22), far = added(off, on, 160, 22), gap = added(off, on, 48, 22);
        const firstSide = added(off2, on2, 38, 22), secondSide = added(off2, on2, 56, 22);
        const bothCentre = added(off, both, 22, 22), hoverCentre = added(off, hovered, 22, 22);
        const hoverFar = added(off, hovered, 160, 22);
        console.log("glow: centre +" + centre + ", 11 radii off +" + far + ", between the capsules +" + gap
                    + "; second only: first +" + firstSide + ", second +" + secondSide
                    + "; hover +" + hoverCentre + " (far +" + hoverFar + "), with a press +" + bothCentre);
        let worst = 0;
        for (let y = 0; y < on.height; y++)
            for (let x = Math.round(on.width * 0.6); x < on.width; x++)
                worst = Math.max(worst, Math.abs(on.red(x, y) - off.red(x, y)), Math.abs(on.alpha(x, y) - off.alpha(x, y)));
        if (centre < 28 || centre > 33 || far !== 0 || gap !== 0 || worst !== 0 || firstSide !== 0 || secondSide < 8
                || Math.abs(hoverCentre - centre * GridStyle.pillHoverGlow) > 2 || hoverFar !== 0 || Math.abs(bothCentre - centre) > 1)
            fail("the touch glow is off (far side differs by " + worst + ")");
    }
    // The parity states, two to a row: the right column a half device pixel
    // off the grid, as are odd rows (the Grid's pill sits at y 34.5 at 1.5).
    Window {
        id: parityWindow
        visible: true
        width: 800; height: Math.ceil(test.parityCases.length / 2) * 70 + 10
        color: "black"
        Repeater {
            id: parityBlobs
            model: test.parityCases
            GlassBlob {
                required property var modelData
                required property int index
                readonly property var shape: modelData.shape
                readonly property var geo: modelData.geo
                // As HeaderActions' glass.
                readonly property real bleedX: 40
                readonly property real bleedY: 8
                function place(r) { return Qt.rect(r.x + bleedX, r.y + bleedY, r.width, r.height); }
                x: 4 + 400 * (index % 2) + (index % 2) / 3
                y: 6 + 70 * Math.floor(index / 2) + (Math.floor(index / 2) % 2) / 3
                width: geo.width + bleedX * 2; height: geo.size + bleedY * 2
                coverageOnly: 1
                inset: 0
                cornerExponent: geo.exponent
                capReach: geo.reach || 1
                capJunctionExponent: geo.junction || geo.exponent
                first: place(shape.folder)
                second: place(shape.field)
                bridge: Qt.vector4d(shape.bridge.x1 + bleedX, shape.bridge.x2 + bleedX, shape.bridge.x + bleedX, shape.bridge.height)
                bridgeRadius: shape.bridge.radius
                melt: shape.melt
                meltRadius: shape.meltRadius
                pillMerge: shape.pillMerge
                firstSlack: shape.folderSlack
                facingCircle: shape.facingCircle
                neckY: shape.neckY + bleedY
            }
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
            const image = lookup.grabImage(parityWindow.contentItem);
            const dpr = image.width / parityWindow.width;
            const dump = Quickshell.env("GLASSBLOB_DUMP");
            if (dump) image.save(dump + "/parity.png");
            const started = Date.now();
            for (let i = 0; i < test.parityCases.length; i++)
                test.checkParity(image, dpr, parityBlobs.itemAt(i), test.parityCases[i]);
            console.log("parity: " + test.parityCases.length + " states at scale " + dpr + " in " + (Date.now() - started) + " ms");
            if (test.failed) return;
            test.checkGlow();
            if (test.failed) return;
            console.log("PASS: GlassBlob matches the tooltip painter and SplitMotion's outline, and glows where touched");
            Qt.quit();
        }
    }
    Timer { interval: 25000; running: true; onTriggered: test.fail("timed out") }
}
