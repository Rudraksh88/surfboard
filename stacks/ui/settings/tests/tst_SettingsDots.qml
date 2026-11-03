import QtQuick
import QtTest
import ".." as Settings
import "../controls" as Controls
import "../sections" as Sections

// Changed dots are there at once when their page (or row, or the first
// snapshot) is made, and fade only for a change made after that. Rows move
// their text down by Style.rowTextNudge.
Item {
    id: canvas
    width: 900
    height: 1800

    readonly property var layout: ({
        auto_fit_icons: true, bottom_padding: 16, falloff_radius: 220, floating_margin: 4,
        icon_size: 60, indicator_offset: 6, indicator_size: 5, max_zoom: 1.6,
        reserved_top_clearance: 4, side_padding: 12, tile_gap: 8, top_padding: 12,
    })

    Component {
        id: layoutComponent
        Sections.LayoutSection { width: 550 }
    }
    Component {
        id: filesComponent
        Sections.FilesSection { width: 550 }
    }
    Component {
        id: sidebarComponent
        Settings.Sidebar { width: 250; height: 600 }
    }

    TestCase {
        name: "SettingsDots"
        when: windowShown

        function all(item, test, out) {
            const found = out || [];
            if (test(item)) found.push(item);
            for (const child of item.children || []) all(child, test, found);
            return found;
        }
        // every dot made, fading or not (one starting to fade in is at 0, so invisible)
        function dots(item) {
            return all(item, child => child.restorable !== undefined && child.detail !== undefined);
        }
        function recorder() {
            return { preview: () => {}, commit: () => {}, commitPatch: () => {}, reset: () => {} };
        }

        function test_aPageMadeWithChangesShowsItsDotsAtOnce() {
            const section = createTemporaryObject(layoutComponent, canvas, {
                layout: Object.assign({}, canvas.layout, { icon_size: 64, tile_gap: 10 }),
                base: canvas.layout,
                channel: recorder(),
            });
            const made = dots(section);
            compare(made.length, 2);
            for (const dot of made) compare(dot.opacity, 1, "no fade on the page's first frame");
            // a change after that fades in
            section.layout = Object.assign({}, section.layout, { side_padding: 20 });
            const after = dots(section);
            compare(after.length, 3);
            const fresh = after.find(dot => made.indexOf(dot) < 0);
            verify(fresh.opacity < 1, "a new change fades in");
            tryCompare(fresh, "opacity", 1, 1000);
            // and a restore fades out
            section.layout = Object.assign({}, section.layout, { side_padding: 12 });
            verify(fresh.opacity > 0);
            tryCompare(fresh, "visible", false, 1000);
        }

        function test_ruleRowsMadeLaterShowTheirDotsAtOnce() {
            const section = createTemporaryObject(filesComponent, canvas, {
                recentFiles: { app_overrides: { kitty: false }, enabled: true, limit: 10 },
                baseRecent: { app_overrides: {}, enabled: true, limit: 10 },
                menus: {}, baseMenus: {}, channel: recorder(),
            });
            // the catalogue lands after the page (applyCatalog): new rows, not a change
            section.catalog = [{ app_id: "kitty", name: "kitty", icon: null }];
            const rule = all(section, item => item.changed !== undefined && item.chosen !== undefined && item.application.app_id === "kitty")[0];
            const dot = all(rule, item => item.restorable !== undefined && item.visible)[0];
            verify(dot !== undefined);
            compare(dot.opacity, 1);
        }

        function test_theFirstSnapshotPutsSidebarDotsUpAtOnce() {
            const sidebar = createTemporaryObject(sidebarComponent, canvas, { changes: {}, connected: false });
            // one dot per section, in the list's order
            const dot = all(sidebar, item => item.width === 6 && item.height === 6 && item.children.length === 2);
            compare(dot.length, sidebar.sections.length);
            const index = id => sidebar.sections.findIndex(section => section.id === id);
            sidebar.changes = { layout: true, presets: true };
            sidebar.connected = true;
            compare(dot[index("layout")].opacity, 1, "no fade on connect");
            compare(dot[index("presets")].opacity, 1, "no fade on connect");
            compare(dot[index("behavior")].opacity, 0);
            tryCompare(sidebar, "settled", true, 1000);
            sidebar.changes = { layout: true, behavior: true, presets: true };
            verify(dot[index("behavior")].opacity < 1, "a later change fades in");
            tryCompare(dot[index("behavior")], "opacity", 1, 1000);
            sidebar.changes = { behavior: true, presets: true };
            verify(dot[index("layout")].opacity > 0, "and fades out");
            tryCompare(dot[index("layout")], "visible", false, 1000);
        }

        function test_rowTextMovesDownByTheNudge() {
            const row = createTemporaryObject(Qt.createComponent("../controls/ToggleRow.qml"), canvas,
                                              { width: 500, label: "Include pins", hint: "Embed a copy", current: false });
            const copy = row.children.find(child => child.height === Settings.Style.labelLine + 2 + Settings.Style.hintLine);
            verify(copy !== undefined);
            compare(row.textNudge, Settings.Style.rowTextNudge(row.Window.window.devicePixelRatio));
            compare(copy.y, row.place(copy.height) + row.textNudge);
            compare(Settings.Style.rowTextNudge(1.5), 2 / 3);
            compare(Settings.Style.rowTextNudge(1), 1);
            compare(Settings.Style.rowTextNudge(2), 0.5);
        }
    }
}
