import QtQuick
import QtTest
import ".." as Dock

// The real IconRestack.qml against a stand-in icon window (docs/qml-dock-port.md
// "Output loss"). The stand-in follows shell.qml's binding unless the
// compositor took its surface (`closed`: Quickshell closes the window behind
// the shell's back); showing it again makes a new surface.
Item {
    id: canvas
    width: 200
    height: 100

    Component {
        id: fixtureComponent
        Item {
            id: fixture
            property alias restack: restack
            property alias dock: dock
            property alias win: win
            property alias magnifier: magnifier
            property alias interaction: interaction
            QtObject {
                id: dock
                property bool iconsStacked: false
                property var messages: []
                function send(message) { messages.push(message); }
            }
            QtObject {
                id: win
                property bool closed: false
                property int shows: 0
                property var changes: []
                readonly property bool wanted: dock.iconsStacked && !restack.remapping
                readonly property bool visible: wanted && !closed
                onWantedChanged: if (wanted) { closed = false; shows++; }
                onVisibleChanged: {
                    changes.push(visible);
                    restack.visibleChanged();
                }
            }
            QtObject {
                id: magnifier
                property int calls: 0
                function hostLeft() { calls++; }
            }
            QtObject {
                id: interaction
                property int calls: 0
                function left() { calls++; }
            }
            Dock.IconRestack {
                id: restack
                dock: dock
                window: win
                magnifier: magnifier
                interaction: interaction
            }
        }
    }

    TestCase {
        name: "DockIconRestack"

        function fixture(stacked) {
            const result = createTemporaryObject(fixtureComponent, canvas);
            verify(result);
            result.dock.iconsStacked = stacked;
            return result;
        }

        function lostMessages(f) {
            return f.dock.messages.filter(m => m.type === "surfacelost").length;
        }

        function test_theFirstMapIsNotALoss() {
            const f = fixture(false);
            verify(!f.win.visible);
            f.dock.iconsStacked = true;
            verify(f.win.visible);
            compare(f.dock.messages.length, 0);
            verify(!f.restack.lost);
        }

        function test_aLostWindowReportsOnceAndDropsItsHover() {
            const f = fixture(true);
            f.win.closed = true;
            verify(!f.win.visible);
            verify(f.restack.lost);
            compare(lostMessages(f), 1);
            compare(f.magnifier.calls, 1);
            compare(f.interaction.calls, 1);
            f.restack.visibleChanged();
            compare(lostMessages(f), 1);
        }

        function test_aRestackShowsALostWindowAgain() {
            const f = fixture(true);
            f.win.closed = true;
            const shows = f.win.shows;
            f.restack.remap();
            tryVerify(() => f.win.visible);
            compare(f.win.shows, shows + 1);
            verify(!f.restack.lost);
            verify(!f.restack.remapping);
            compare(lostMessages(f), 1);
        }

        function test_aRestackOfAMappedWindowPassesThroughHidden() {
            const f = fixture(true);
            f.win.changes = [];
            const shows = f.win.shows;
            f.restack.remap();
            tryVerify(() => !f.restack.remapping);
            compare(f.win.changes, [false, true]);
            compare(f.win.shows, shows + 1);
            compare(lostMessages(f), 0);
        }

        function test_aRestackBeforeTheFirstMapWaitsForIt() {
            const f = fixture(false);
            f.restack.remap();
            verify(!f.restack.remapping);
            wait(0);
            verify(!f.win.visible);
            compare(f.win.shows, 0);
        }

        function test_aLossDuringTheRemapIsOurOwn() {
            const f = fixture(true);
            f.restack.remap();
            verify(f.restack.remapping);
            verify(!f.win.visible);
            verify(!f.restack.lost);
            tryVerify(() => f.win.visible);
            compare(lostMessages(f), 0);
        }
    }
}
