import QtQuick
import QtTest
import ".." as Dock

// The real Interaction.qml's left click with and without Shift, and its
// middle click, against stand-ins for the dock, its tiles and popups: both
// run the menu's New Window verb and open a folder in the file manager; tiles
// without a launch verb take the plain click on Shift and nothing on middle.
Item {
    id: canvas
    width: 200
    height: 100

    Component {
        id: fixtureComponent
        Item {
            id: fixture
            property alias interaction: interaction
            property alias dock: dock
            property alias tileSet: tileSet
            property alias popups: popups
            QtObject {
                id: dock
                property bool startupDone: true
                property bool hidden: false
                property var messages: []
                function send(message) { messages.push(message); }
            }
            QtObject {
                id: tileSet
                property var displayTiles: []
                property var launching: []
                function keyOf(g) { return g.id; }
                function isSeparator(g) { return g.kind === "separator"; }
                function isRunning(g) { return (g.windows || []).length > 0; }
                function markLaunching(g) { launching.push(g.id); }
            }
            QtObject {
                id: popups
                property var thumbs: null
                property real lastPressAt: 0
                property real clickGraceMs: 0
                property int dismissals: 0
                property var opened: []
                property var stacks: []
                function toggleStack(g) {
                    if (g.kind !== "folder") return false;
                    stacks.push(g.id);
                    return true;
                }
                function dismiss() { dismissals++; }
                function openNow(g) { opened.push(g.id); }
            }
            QtObject {
                id: menus
                function dismissNative() {}
            }
            QtObject {
                id: drag
                property bool justDragged: false
            }
            // Every point hits the first tile.
            QtObject {
                id: tiles
                function hitAt(x, y) { return tileSet.displayTiles.length ? 0 : -1; }
            }
            Dock.Interaction {
                id: interaction
                dock: dock
                tileSet: tileSet
                menus: menus
                popups: popups
                magnifier: null
                drag: drag
                tiles: tiles
            }
        }
    }

    TestCase {
        name: "DockInteraction"

        function app(over) {
            return Object.assign({
                id: "pin-1", kind: "app", app_id: "org.example.App",
                windows: [], desktop_actions: [],
            }, over || {});
        }

        function click(tile, modifiers, button) {
            const f = createTemporaryObject(fixtureComponent, canvas);
            verify(f);
            f.tileSet.displayTiles = [tile];
            f.interaction.pressTarget = { key: tile.id, strip: false };
            f.interaction.clicked(10, 10, button === undefined ? Qt.LeftButton : button, modifiers);
            return f;
        }

        function test_shiftClickOpensANewWindowOfARunningApp() {
            const running = app({ windows: [{ uuid: "w1", active: true }] });
            const f = click(running, Qt.ShiftModifier);
            compare(f.dock.messages, [{ type: "launch", app_id: "org.example.App" }]);
            compare(f.tileSet.launching, []);
            compare(f.popups.dismissals, 1);
            // Without Shift the same click minimizes the active window.
            compare(click(running, Qt.NoModifier).dock.messages, [{ type: "minimize", uuid: "w1" }]);
        }

        function test_shiftClickOnAGroupSkipsThePopup() {
            const f = click(app({ windows: [{ uuid: "w1" }, { uuid: "w2" }] }), Qt.ShiftModifier);
            compare(f.popups.opened, []);
            compare(f.dock.messages, [{ type: "launch", app_id: "org.example.App" }]);
        }

        function test_shiftClickRunsADeclaredNewWindowAction() {
            const f = click(app({
                windows: [{ uuid: "w1" }],
                desktop_actions: [{ id: "new-window", label: "New Window" }],
            }), Qt.ShiftModifier);
            compare(f.dock.messages, [{ type: "launchaction", app_id: "org.example.App", action: "new-window" }]);
        }

        function test_shiftClickOnAStoppedAppLaunchesWithTheBounce() {
            const f = click(app(), Qt.ShiftModifier);
            compare(f.dock.messages, [{ type: "launch", app_id: "org.example.App" }]);
            compare(f.tileSet.launching, ["pin-1"]);
        }

        function test_shiftClickOpensAFolderInTheFileManager() {
            const f = click({ id: "downloads", kind: "folder", windows: [] }, Qt.ShiftModifier);
            compare(f.dock.messages, [{ type: "openfolder", id: "downloads" }]);
            compare(f.popups.stacks, []);
        }

        function test_shiftClickWithoutALaunchVerbIsAPlainClick() {
            const f = click(app({ app_id: "surfboard-settings-surface", windows: [{ uuid: "s1" }] }),
                            Qt.ShiftModifier | Qt.ControlModifier);
            compare(f.dock.messages, [{ type: "activate", uuid: "s1" }]);
        }

        function test_middleClickRunsTheSameVerb() {
            const declared = app({
                windows: [{ uuid: "w1", active: true }],
                desktop_actions: [{ id: "new-window", label: "New Window" }],
            });
            compare(click(declared, Qt.NoModifier, Qt.MiddleButton).dock.messages,
                    [{ type: "launchaction", app_id: "org.example.App", action: "new-window" }]);
            const stopped = click(app(), Qt.NoModifier, Qt.MiddleButton);
            compare(stopped.dock.messages, [{ type: "launch", app_id: "org.example.App" }]);
            compare(stopped.tileSet.launching, ["pin-1"]);
            compare(click({ id: "downloads", kind: "folder", windows: [] }, Qt.NoModifier, Qt.MiddleButton).dock.messages,
                    [{ type: "openfolder", id: "downloads" }]);
            compare(click(app({ app_id: "surfboard-settings-surface", windows: [{ uuid: "s1" }] }),
                          Qt.NoModifier, Qt.MiddleButton).dock.messages, []);
        }
    }
}
