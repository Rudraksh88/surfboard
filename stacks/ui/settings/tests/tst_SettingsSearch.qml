import QtQuick
import QtTest
import ".." as Settings
import "../sections" as Sections

// The sidebar's search (docs/settings-search.md) in the window's shell as
// SettingsWindow builds it: results in place of the section list, the keys
// between the field, the results and the list, and a picked result opening
// its section with its row (or the row that would show it) flashed.
Item {
    id: canvas
    width: 900
    height: 650

    property string section: "layout"
    property int escapes: 0
    property var channel: recorder()
    readonly property var layout: ({
        auto_fit_icons: true, bottom_padding: 16, falloff_radius: 220, floating_margin: 4,
        icon_size: 60, indicator_offset: 6, indicator_size: 5, max_zoom: 1.6,
        reserved_top_clearance: 4, side_padding: 12, tile_gap: 8, top_padding: 12,
    })
    readonly property var behavior: ({
        current_desktop_only: true, hover_delay_ms: 0, launch_animation: "a",
        thumbnail_dwell_ms: 350, thumbnail_grace_ms: 250, tooltip_enabled: true, tooltip_offset_px: -4,
        visibility: {
            animation_ms: 280, dodge_gap_px: 0, edge_sensitivity_px: 1, edge_span_dynamic: true,
            edge_span_px: 1360, hide_delay_ms: 0, mode: "always_visible", reveal_delay_ms: 0,
            settings_reveal: false,
        },
    })

    function recorder() {
        const log = [];
        return {
            log: log,
            preview: (...args) => log.push(["preview"].concat(args)),
            commit: (...args) => log.push(["commit"].concat(args)),
            commitPatch: patch => log.push(["commitPatch", patch]),
            reset: extra => log.push(["reset", extra]),
        };
    }

    Item {
        id: shell
        anchors.fill: parent
        focus: true

        Keys.onPressed: event => {
            if (event.key === Qt.Key_Escape) {
                event.accepted = true;
                canvas.escapes += 1;
                return;
            }
            if (sidebar.searchKey(event)) return;
            pane.scrollKey(event);
        }
        TapHandler {
            onPressedChanged: if (pressed) shell.forceActiveFocus()
        }

        Settings.Sidebar {
            id: sidebar
            width: 250
            height: parent.height
            selected: canvas.section
            connected: true
            onSelect: section => canvas.section = section
            onOpenResult: entry => {
                canvas.section = entry.section;
                pane.showEntry(entry);
            }
        }
        Settings.SectionPane {
            id: pane
            x: 250
            width: parent.width - x
            height: parent.height
            connected: true
            section: ({ layout: layoutPage, behavior: behaviorPage })[canvas.section] || emptyPage
        }
        Settings.FocusKeeper {
            anchors.fill: parent
            fallback: shell
        }
    }

    Component {
        id: layoutPage
        Sections.LayoutSection {
            layout: canvas.layout
            base: canvas.layout
            channel: canvas.channel
        }
    }
    Component {
        id: behaviorPage
        Sections.BehaviorSection {
            behavior: canvas.behavior
            base: canvas.behavior
            channel: canvas.channel
            dockMode: "floating"
            baselineDockMode: "floating"
        }
    }
    Component {
        id: emptyPage
        Item { height: 100 }
    }

    TestCase {
        name: "SettingsSearch"
        when: windowShown

        function init() {
            canvas.section = "layout";
            canvas.escapes = 0;
            searchInput().text = "";
            shell.forceActiveFocus();
        }

        function focused() {
            return shell.Window.activeFocusItem;
        }
        function find(item, test) {
            if (test(item)) return item;
            const kids = item.children || [];
            for (let i = 0; i < kids.length; i++) {
                const found = find(kids[i], test);
                if (found) return found;
            }
            return null;
        }
        function searchInput() {
            return find(sidebar, item => item.activeFocusOnTab === true && item.cursorPosition !== undefined);
        }
        function sectionList() {
            return find(sidebar, item => item.objectName === "sectionList");
        }
        function results() {
            return find(sidebar, item => item.currentId !== undefined && item.items !== undefined);
        }
        function flash() {
            return find(pane, item => item.strength !== undefined && item.borderWidth !== undefined);
        }
        function row(label) {
            return find(pane.page, item => item.label === label && item.sendCommit !== undefined);
        }
        function type(text) {
            for (const c of text) keyClick(c);
        }
        function ids() {
            return results().items.map(item => item.entry.id);
        }
        // the flash over `item` (a row: inside the card's border)
        function verifyFlashOver(item) {
            const f = flash();
            tryVerify(() => f.strength > 0, 1000);
            const r = item.mapToItem(pane.flickable.contentItem, 0, 0, item.width, item.height);
            fuzzyCompare(f.x, r.x + 3, 0.01);
            fuzzyCompare(f.y, r.y + 3, 0.01);
            fuzzyCompare(f.height, r.height - 6, 0.01);
        }

        function test_typingShowsResultsInPlaceOfTheSections() {
            sidebar.focusSearch();
            compare(focused(), searchInput());
            verify(sectionList().visible);
            verify(!results().visible);
            type("mag");
            verify(!sectionList().visible);
            verify(results().visible);
            compare(ids()[0], "layout/Icons/Magnification");
            compare(results().currentId, "layout/Icons/Magnification");
            // typing navigates nothing
            compare(canvas.section, "layout");
            searchInput().text = "";
            verify(sectionList().visible);
            verify(!results().visible);
        }

        function test_returnOpensTheTopHitAndFlashesItsRow() {
            sidebar.focusSearch();
            type("hover intent");
            keyClick(Qt.Key_Return);
            compare(canvas.section, "behavior");
            const hover = row("Hover intent");
            verify(hover !== null);
            verifyFlashOver(hover);
            // glided into view, clear of the column's bottom edge
            tryVerify(() => {
                const r = hover.mapToItem(pane.flickable, 0, 0, hover.width, hover.height);
                return r.y >= 0 && r.y + r.height <= pane.flickable.height;
            }, 2000);
            // the query and the focus stay
            compare(searchInput().text, "hover intent");
            compare(focused(), searchInput());
        }

        function test_aHiddenRowShowsTheRowThatWouldShowIt() {
            sidebar.focusSearch();
            type("dodge clearance");
            compare(ids()[0], "behavior/Visibility/Dodge clearance");
            keyClick(Qt.Key_Return);
            compare(canvas.section, "behavior");
            // always visible: the clearance and Match dock width are hidden
            verify(!row("Dodge clearance").visible);
            verifyFlashOver(row("Behavior mode"));
        }

        function test_downStepsTheResultsAndOpensEach() {
            sidebar.focusSearch();
            type("delay");
            const list = ids();
            verify(list.length >= 3);
            keyClick(Qt.Key_Down);
            compare(focused(), results());
            // arriving opens nothing
            compare(results().currentId, list[0]);
            compare(canvas.section, "layout");
            keyClick(Qt.Key_Down);
            compare(results().currentId, list[1]);
            compare(canvas.section, results().current.section);
            keyClick(Qt.Key_Up);
            compare(results().currentId, list[0]);
            // Up from the first goes back to the field, caret at the end
            keyClick(Qt.Key_Up);
            compare(focused(), searchInput());
            compare(searchInput().selectedText, "");
            compare(searchInput().cursorPosition, 5);
        }

        function test_theHighlightKeepsToItsSetting() {
            sidebar.focusSearch();
            type("zoom");
            const second = ids()[1];
            keyClick(Qt.Key_Down);
            keyClick(Qt.Key_Down);
            compare(results().currentId, second);
            keyClick(Qt.Key_Escape);
            compare(focused(), searchInput());
            // still found: still highlighted, wherever it ranks now
            type(" ");
            compare(results().currentId, second);
            // gone: the top hit
            type("spread");
            compare(results().currentId, ids()[0]);
        }

        function test_escapeClearsThenLeavesThenReachesTheShell() {
            sidebar.focusSearch();
            type("tile");
            keyClick(Qt.Key_Escape);
            compare(searchInput().text, "");
            compare(focused(), searchInput());
            keyClick(Qt.Key_Escape);
            compare(focused(), sectionList());
            compare(canvas.escapes, 0);
            keyClick(Qt.Key_Escape);
            compare(canvas.escapes, 1);
        }

        function test_slashFocusesTheSearchOutsideTextFields() {
            sectionList().forceActiveFocus();
            keyClick("/");
            compare(focused(), searchInput());
            // in the field it is text
            keyClick("/");
            compare(searchInput().text, "/");
        }

        function field() {
            return find(sidebar, item => item.focusField !== undefined && item.bounceTap !== undefined);
        }
        // Ctrl+F and `/` focus the field as a short tap does: it grows and
        // bounces back to its size.
        function test_aKeyboardFocusBounces() {
            const f = field();
            sidebar.focusSearch();
            verify(f.bounceHeld);
            tryVerify(() => f.bounce.scale > 1.02 && f.contentScale > 1.02, 1000);
            tryCompare(f, "bouncing", false, 2000);
            compare(f.bounce.scale, 1);
            compare(f.contentScale, 1);
            sectionList().forceActiveFocus();
            keyClick("/");
            compare(focused(), searchInput());
            verify(f.bouncing);
            tryCompare(f, "bouncing", false, 2000);
            compare(f.bounce.scale, 1);
            compare(f.contentScale, 1);
        }

        // A press on the pill outside the text's line focuses the field on
        // the press; a focused field keeps its focus through it, so its `/`
        // never shows under the bounce.
        function test_aPressOnThePillKeepsItsFocus() {
            const f = field();
            const hint = find(f, item => item.text === "/" && item.cursorPosition === undefined);
            verify(hint !== null);
            tryCompare(hint, "opacity", 1, 1000);
            // above the text's line, then on the magnifier
            mousePress(f, f.width / 2, 3);
            compare(focused(), searchInput());
            mouseRelease(f, f.width / 2, 3);
            tryCompare(hint, "opacity", 0, 1000);
            let lost = 0;
            const watch = () => { if (!searchInput().activeFocus) lost++; };
            searchInput().activeFocusChanged.connect(watch);
            for (const [x, y] of [[f.width / 2, 3], [f.width / 2, f.height - 3], [18, f.height / 2]]) {
                mousePress(f, x, y);
                verify(f.bounceHeld);
                mouseRelease(f, x, y);
            }
            searchInput().activeFocusChanged.disconnect(watch);
            compare(lost, 0);
            compare(hint.opacity, 0);
            tryCompare(f, "bouncing", false, 2000);
        }

        // Dragged, the glass pill stretches along the drag and springs home;
        // the plain pill holds its shape.
        function test_aDragStretchesTheGlassPill() {
            const f = field();
            const y = f.height / 2;
            sidebar.glassLights = true;
            mousePress(f, 40, y);
            mouseMove(f, 100, y);
            mouseMove(f, 600, y);
            tryVerify(() => f.dragShape.width > f.width + 2 && f.dragShape.height < f.height, 2000);
            verify(f.dragShape.shiftX > 0);
            mouseRelease(f, 600, y);
            tryCompare(f, "dragging", false, 3000);
            compare(f.dragShape.width, f.width);
            compare(f.dragShape.shiftX, 0);

            // at the window's right edge it has all of its reach
            mousePress(f, 40, y);
            const edge = f.mapFromItem(null, canvas.width - 1, 0).x;
            mouseMove(f, edge / 2, y);
            mouseMove(f, edge, y);
            tryVerify(() => Math.abs(f.drag.x - 6.3) < 0.1, 2000);
            mouseRelease(f, edge, y);
            tryCompare(f, "dragging", false, 3000);

            sidebar.glassLights = false;
            mousePress(f, 40, y);
            mouseMove(f, 600, y);
            wait(100);
            compare(f.dragShape.width, f.width);
            mouseRelease(f, 600, y);
        }

        // The contents ride the glass home but not its recoil: once back at
        // rest they hold still while the glass's spring settles.
        function test_theContentsSettleWithoutTheGlasssTail() {
            const f = field();
            const y = f.height / 2;
            sidebar.glassLights = true;
            const scales = [], glass = [], shifts = [];
            const onScale = () => scales.push(f.contentScale);
            const onBounce = () => glass.push(f.bounce.scale);
            const onShift = () => shifts.push(f.contentShiftX);
            f.contentScaleChanged.connect(onScale);
            f.bounceChanged.connect(onBounce);
            f.contentShiftXChanged.connect(onShift);
            mousePress(f, 40, y);
            mouseMove(f, 100, y);
            mouseMove(f, 600, y);
            tryVerify(() => f.contentShiftX > 1, 2000);
            mouseRelease(f, 600, y);
            tryCompare(f, "bouncing", false, 3000);
            tryCompare(f, "dragging", false, 3000);
            f.contentScaleChanged.disconnect(onScale);
            f.bounceChanged.disconnect(onBounce);
            f.contentShiftXChanged.disconnect(onShift);
            // the glass recoiled below its size; the contents never did, and
            // were still from the moment they came home
            verify(glass.some(v => v < 1), "the glass undershot");
            verify(scales.every(v => v >= 1), JSON.stringify(scales));
            compare(scales[scales.length - 1], 1);
            compare(scales.indexOf(1), scales.length - 1);
            verify(shifts.every(v => v >= 0), JSON.stringify(shifts));
            compare(shifts.indexOf(0), shifts.length - 1);
            sidebar.glassLights = false;
        }

        function test_noResultsSaysSo() {
            sidebar.focusSearch();
            type("qwertyuiop");
            compare(ids().length, 0);
            const none = find(results(), item => item.text === "No Results");
            verify(none !== null && none.visible);
            // nothing to open or step into
            keyClick(Qt.Key_Return);
            compare(canvas.section, "layout");
            keyClick(Qt.Key_Down);
            verify(focused() !== results());
        }
    }
}
