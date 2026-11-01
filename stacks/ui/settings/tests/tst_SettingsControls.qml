import QtQuick
import QtTest
import Surfboard.Stacks.Native
import ".." as Settings
import "../controls" as Controls

Item {
    id: canvas
    width: 900
    height: 650

    Component {
        id: sliderComponent
        Controls.SliderRow {
            width: 550
            source: ({ amount: 10 })
            base: ({ amount: 0 })
            key: "amount"
            min: 0
            max: 100
        }
    }

    Component {
        id: pickerComponent
        Item {
            id: fixture
            width: canvas.width
            height: canvas.height
            property alias well: well
            property alias otherWell: otherWell
            property int backgroundClicks: 0

            Keys.onEscapePressed: if (Settings.Overlays.open) Settings.Overlays.current.cancel()
            TapHandler {
                onPressedChanged: if (pressed) fixture.forceActiveFocus()
            }
            MouseArea {
                anchors.fill: parent
                onClicked: fixture.backgroundClicks += 1
            }
            Controls.ColorWell {
                id: well
                x: 200
                y: 100
                value: "#111111"
            }
            Controls.ColorWell {
                id: otherWell
                x: 400
                y: 100
                value: "#3366CC"
            }
            Settings.OverlayLayer {
                anchors.fill: parent
            }
        }
    }

    TestCase {
        name: "SettingsControls"
        when: windowShown

        SignalSpy { id: commits; signalName: "commit" }
        SignalSpy { id: previews; signalName: "preview" }

        function cleanup() {
            Settings.Overlays.dismiss();
            // Let any fading picker finish before its well is destroyed.
            wait(150);
            commits.target = null;
            previews.target = null;
            commits.clear();
            previews.clear();
        }

        function slider() {
            const row = createTemporaryObject(sliderComponent, canvas);
            verify(row !== null);
            commits.target = row;
            verify(waitForRendering(row));
            return row;
        }

        function picker() {
            const fixture = createTemporaryObject(pickerComponent, canvas);
            verify(fixture !== null);
            commits.target = fixture.well;
            previews.target = fixture.well;
            verify(waitForRendering(fixture));
            mouseClick(fixture.well, 30, 13);
            verify(fixture.well.open);
            tryCompare(fixture.well.picker, "shown", 1);
            return fixture;
        }

        function test_sliderReleaseBeforeHostEcho() {
            const row = slider();
            const range = findChild(row, "valueSlider");
            verify(range !== null);
            mousePress(range, range.width / 2, range.height / 2);
            compare(row.draft, 50);
            compare(row.value, 10, "the host has not echoed the preview yet");
            mouseRelease(range, range.width / 2, range.height / 2);
            compare(commits.count, 1);
            compare(commits.signalArguments[0][0], 50);
            compare(row.draft, 50);
            verify(!row.editing);
            // Canonical echoes still take over after release, including clamps.
            row.source = { amount: 45 };
            compare(row.draft, 45);
        }

        function test_sliderIdleCommitBeforeHostEcho() {
            const row = slider();
            row.schedule(11);
            tryCompare(commits, "count", 1);
            compare(commits.signalArguments[0][0], 11);
            compare(row.draft, 11);
            verify(!row.editing);
        }

        function test_clickingWellClosesPicker() {
            const fixture = picker();
            mouseClick(fixture.well, 30, 13);
            verify(!fixture.well.open);
            verify(!Settings.Overlays.open);
            compare(fixture.backgroundClicks, 0);
        }

        function test_switchingWellsOpensTheNewPicker() {
            const fixture = picker();
            mouseClick(fixture.otherWell, 30, 13);
            verify(!fixture.well.open);
            verify(fixture.otherWell.open);
            compare(Settings.Overlays.current, fixture.otherWell.picker);
        }

        function test_outsideDismissal_data() {
            return [
                { tag: "content receives the click", x: 650, y: 400, clicks: 1 },
                { tag: "header does not start a move", x: 350, y: 40, clicks: 0 },
                { tag: "edge does not start a resize", x: 898, y: 400, clicks: 0 },
            ];
        }

        function test_outsideDismissal(data) {
            const fixture = picker();
            mouseClick(fixture, data.x, data.y);
            verify(!fixture.well.open);
            verify(!Settings.Overlays.open);
            compare(fixture.backgroundClicks, data.clicks);
        }

        function test_escapeDuringColorDrag() {
            const fixture = picker();
            const well = fixture.well;
            const closing = well.picker;
            const field = findChild(closing, "saturationField");
            verify(field !== null);
            mousePress(field, 150, 45);
            verify(well.draft !== "#111111");
            keyClick(Qt.Key_Escape);
            verify(!well.open);
            compare(well.draft, "#111111");
            mouseRelease(field, 150, 45);
            compare(commits.count, 0, "a canceled drag must not commit during its exit animation");
            compare(well.draft, "#111111");
            compare(previews.signalArguments[previews.count - 1][0], "#111111");
            wait(150);
            compare(commits.count, 0);
        }

        function test_colorDragCommitsOnRelease() {
            const fixture = picker();
            const well = fixture.well;
            const field = findChild(well.picker, "saturationField");
            verify(field !== null);
            mousePress(field, 150, 45);
            verify(well.draft !== "#111111");
            mouseRelease(field, 170, 65);
            compare(commits.count, 1);
            compare(commits.signalArguments[0][0], well.draft);
            Settings.Overlays.dismiss();
            compare(commits.count, 1, "closing must not duplicate the release commit");
        }
    }
}
