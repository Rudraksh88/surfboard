import QtQuick
import QtQuick.Effects
import QtTest
import Surfboard.Stacks.Native
import "../surfaces/thumbnail"

Item {
    width: 140; height: 140
    Rectangle {
        id: photo
        width: 62; height: 40
        color: "transparent"
        visible: false
        layer.enabled: true
        layer.smooth: true
    }
    Rectangle {
        id: canvas
        anchors.fill: parent
        color: "black"
        Item {
            id: frame
            x: 35; y: 35
            width: 62; height: 62
            layer.enabled: false
            layer.effect: MultiEffect {
                shadowEnabled: true
                shadowBlur: 1.0
                blurMax: 32
                shadowColor: Qt.rgba(0, 0, 0, 0.5)
                shadowHorizontalOffset: 0
                shadowVerticalOffset: 4
                autoPaddingEnabled: true
            }
            ThumbnailSurface {
                id: thumbnail
                anchors.centerIn: parent
                source: photo
                bodySize: Qt.size(62, 40)
            }
        }
    }
    TestCase {
        name: "ThumbnailCoverage"
        when: windowShown

        function init() {
            canvas.color = "black";
            thumbnail.filmstrip = false;
            photo.color = "transparent";
            frame.rotation = 0;
            frame.scale = 1;
            frame.x = 35;
            frame.layer.enabled = false;
            thumbnail.frameWidth = 2;
            thumbnail.cornerRadius = 7;
            thumbnail.frameColor = Qt.rgba(1, 1, 1, 0.3);
        }

        function test_frameMass_data() {
            return [
                {tag: "aligned", angle: 0, phase: 0, scale: 1},
                {tag: "tilted", angle: 7, phase: 0, scale: 1},
                {tag: "tilted-fractional", angle: 17, phase: 0.37, scale: 1},
                {tag: "opening", angle: 11, phase: 0.61, scale: 0.8},
                {tag: "accepted-shadow-tilted", angle: 17, phase: 0.37, scale: 1, shadow: true},
                {tag: "accepted-shadow-opening", angle: 11, phase: 0.61, scale: 0.8, shadow: true}
            ];
        }

        // A transparent photo isolates the white ring over black: summed red
        // measures its alpha area through rotation, phase and scale.
        function frameMass(capture) {
            let mass = 0;
            for (let y = 0; y < capture.height; y++)
                for (let x = 0; x < capture.width; x++)
                    mass += capture.red(x, y) / 255;
            return mass;
        }

        function test_frameMass(data) {
            let referenceMass = 0;
            if (data.shadow) {
                frame.layer.enabled = true;
                thumbnail.cornerRadius = 0;
                thumbnail.frameColor = Qt.rgba(1, 1, 1, 0.7);
                verify(waitForRendering(canvas));
                // The accepted layer clips some exterior coverage at its
                // bounds. Check conservation against that same resting raster;
                // only the direct shader path is compared with analytic area.
                referenceMass = frameMass(grabImage(canvas));
            }
            frame.rotation = data.angle;
            frame.x += data.phase;
            frame.scale = data.scale;
            verify(waitForRendering(canvas));
            const capture = grabImage(canvas);
            const dpr = capture.width / canvas.width;
            const mass = frameMass(capture);
            const outerArea = 62 * 40 - (4 - Math.PI) * 7 * 7;
            const innerArea = 58 * 36 - (4 - Math.PI) * 5 * 5;
            const expected = data.shadow ? referenceMass * data.scale * data.scale
                : (outerArea - innerArea) * 0.3 * Math.pow(data.scale * dpr, 2);
            verify(Math.abs(mass / expected - 1) < 0.025,
                "frame alpha area: " + mass + ", expected " + expected);
        }

        function test_photoAndExterior() {
            photo.color = "#4080c0";
            frame.rotation = 17;
            frame.layer.enabled = true;
            verify(waitForRendering(canvas));
            const capture = grabImage(canvas);
            const dpr = capture.width / canvas.width;
            const x = Math.round((frame.x + frame.width / 2) * dpr);
            const y = Math.round((frame.y + frame.height / 2) * dpr);
            compare(capture.alpha(x, y), 255);
            compare(capture.red(x, y), 64);
            compare(capture.green(x, y), 128);
            compare(capture.blue(x, y), 192);
            compare(capture.red(0, 0), 0);
            compare(capture.green(0, 0), 0);
            compare(capture.blue(0, 0), 0);
        }

        function test_filmstripPictureRailsAndHoles() {
            canvas.color = "#204060";
            photo.color = "#4080c0";
            thumbnail.filmstrip = true;
            verify(waitForRendering(canvas));
            const capture = grabImage(canvas);
            const dpr = capture.width / canvas.width;
            const centerX = frame.x + frame.width / 2;
            const centerY = frame.y + frame.height / 2;
            const at = v => Math.floor(v * dpr);
            // Center retains the video; rails stay opaque black throughout.
            compare(capture.blue(at(centerX), at(centerY)), 192);
            const railX = centerX - 31 + 3;
            const top = centerY - 20;
            for (const railY of [top + 1 + 7.6, top + 1 + 30.4]) {
                compare(capture.red(at(railX), at(railY)), 0);
                compare(capture.green(at(railX), at(railY)), 0);
                compare(capture.blue(at(railX), at(railY)), 0);
            }
            // Sprockets blend 30% white over the backdrop, with no dark rail fill beneath.
            const holeY = top + 1 + 3.8;
            verify(Math.abs(capture.red(at(railX), at(holeY)) - (255 * 0.3 + 32 * 0.7)) <= 1);
            verify(Math.abs(capture.green(at(railX), at(holeY)) - (255 * 0.3 + 64 * 0.7)) <= 1);
            verify(Math.abs(capture.blue(at(railX), at(holeY)) - (255 * 0.3 + 96 * 0.7)) <= 1);
        }
    }
}
