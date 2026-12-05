import QtQuick
import QtTest
import ".." as Settings
import "../controls" as Controls
import "../sections" as Sections

// The keyboard pass (docs/qml-dock-port.md, slice 7): the window's shell as
// SettingsWindow builds it (sidebar, pane, overlay layer, FocusKeeper) on a
// recording channel. Tab order, rings by the last input, each control's keys,
// the menu and the picker from the keyboard, column scrolling and reveal, and
// focus a control loses while it has it.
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
    property var layoutBase: layout
    readonly property var behavior: ({
        current_desktop_only: true, hover_delay_ms: 0, launch_animation: "a",
        thumbnail_dwell_ms: 350, thumbnail_grace_ms: 250, tooltip_enabled: true, tooltip_offset_px: -4,
        visibility: {
            animation_ms: 280, dodge_gap_px: 0, edge_sensitivity_px: 1, edge_span_dynamic: true,
            edge_span_px: 1360, hide_delay_ms: 0, mode: "always_visible", reveal_delay_ms: 0,
            settings_reveal: false,
        },
    })
    readonly property var previews: ({ panel_padding: 12, thumbnail_height: 210, thumbnail_width: 333, tile_gap: 16 })
    readonly property var outline: ({ outline_style: "dual" })

    // a patch channel that records its calls instead of sending them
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
                if (Settings.Overlays.open) Settings.Overlays.current.cancel();
                else canvas.escapes += 1;
                return;
            }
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
        }
        Settings.SectionPane {
            id: pane
            x: 250
            width: parent.width - x
            height: parent.height
            connected: true
            section: ({ layout: layoutPage, behavior: behaviorPage, previews: previewsPage, files: fieldsPage,
                        overlays: overlayPage })[canvas.section]
                || emptyPage
        }
        Settings.OverlayLayer {
            anchors.fill: parent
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
            base: canvas.layoutBase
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
        id: previewsPage
        Sections.PreviewsSection {
            previews: canvas.previews
            base: canvas.previews
            channel: canvas.channel
            onNavigate: target => canvas.section = target
        }
    }
    // the controls no section above has
    Component {
        id: fieldsPage
        Column {
            spacing: 24
            property alias field: field
            property alias well: well
            property alias outlineRow: outlineRow
            Controls.TextField {
                id: field
                width: 200
                placeholder: "Search apps"
            }
            Controls.ColorWell {
                id: well
                value: "#3366CC"
            }
            Controls.OutlineStyleRow {
                id: outlineRow
                source: canvas.outline
                base: canvas.outline
                channel: canvas.channel
            }
        }
    }
    Component {
        id: overlayPage
        Column {
            spacing: 24
            property alias button: button
            property alias well: well
            Item { width: 1; height: 1100 }
            Controls.PopupButton {
                id: button
                value: "a"
                options: [{ value: "a", label: "First" }, { value: "b", label: "Second" }]
            }
            Controls.ColorWell { id: well; value: "#3366CC" }
            Item { width: 1; height: 1100 }
        }
    }
    Component {
        id: emptyPage
        Item { height: 100 }
    }

    TestCase {
        name: "SettingsKeyboard"
        when: windowShown

        SignalSpy { id: spy }

        function init() {
            Settings.Overlays.dismiss();
            // This channel records without echoing. Recreate the page so a
            // preceding test's optimistic draft cannot leak into the next.
            canvas.section = "";
            canvas.section = "layout";
            canvas.layoutBase = canvas.layout;
            canvas.channel.log.length = 0;
            canvas.escapes = 0;
            pane.resetScroll();
            shell.forceActiveFocus();
            Settings.KeyFocus.pressed();
        }
        function cleanup() {
            Settings.Overlays.dismiss();
            // let a fading picker finish before its well goes
            wait(150);
            spy.target = null;
            spy.signalName = "";
            spy.clear();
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
        // the form row an item belongs to
        function rowOf(item) {
            for (let at = item; at; at = at.parent)
                if (at.sendCommit !== undefined && at.label !== undefined) return at;
            return null;
        }
        function row(label) {
            const found = find(pane.page, item => item.label === label && item.sendCommit !== undefined);
            verify(found !== null, label);
            return found;
        }
        function isField(item) {
            return item !== null && item.cursorPosition !== undefined;
        }
        function fieldOf(item) {
            return find(item, isField);
        }
        function ringOf(item) {
            return find(item, ring => ring.focused !== undefined && ring.spread !== undefined);
        }
        function sidebarList() {
            return find(sidebar, item => item.objectName === "sectionList");
        }
        // the search field's text input, the sidebar's first stop
        function searchInput() {
            return find(sidebar, item => item.activeFocusOnTab === true && isField(item));
        }
        function last() {
            const log = canvas.channel.log;
            return log.length ? JSON.stringify(log[log.length - 1]) : "";
        }
        function commits() {
            return canvas.channel.log.filter(entry => entry[0] === "commit" || entry[0] === "commitPatch");
        }

        function test_tabWalksTheSidebarThenThePageInOrder() {
            // the search field first, as macOS's sidebar has it
            keyClick(Qt.Key_Tab);
            compare(focused(), searchInput());
            keyClick(Qt.Key_Tab);
            compare(focused(), sidebarList());
            verify(Settings.KeyFocus.visible);
            // the chosen row wears the ring
            const ring = find(sidebar, item => item.spread !== undefined && item.focused === true);
            verify(ring !== null && ring.visible);

            keyClick(Qt.Key_Tab);
            compare(focused().objectName, "valueSlider");
            compare(rowOf(focused()).label, "Icon size");
            keyClick(Qt.Key_Tab);
            verify(isField(focused()));
            compare(rowOf(focused()).label, "Icon size");
            // Tab selects a field's text, as the page's did
            compare(focused().selectedText, "60");
            keyClick(Qt.Key_Tab);
            compare(focused(), row("Automatically resize to fit"));
            keyClick(Qt.Key_Tab);
            compare(rowOf(focused()).label, "Magnification");

            keyClick(Qt.Key_Tab, Qt.ShiftModifier);
            compare(focused(), row("Automatically resize to fit"));
            keyClick(Qt.Key_Tab, Qt.ShiftModifier);
            compare(rowOf(focused()).label, "Icon size");
            verify(isField(focused()));
        }

        function test_shiftTabWrapsAndSkipsTheLights() {
            // nothing focused: Shift+Tab takes the page's last stop
            keyClick(Qt.Key_Tab, Qt.ShiftModifier);
            verify(isField(focused()));
            compare(rowOf(focused()).label, "Top clearance");
            // backwards from the sidebar, past the search field, wraps there
            // too: the traffic lights are never stops
            sidebarList().forceActiveFocus();
            keyClick(Qt.Key_Tab, Qt.ShiftModifier);
            compare(focused(), searchInput());
            keyClick(Qt.Key_Tab, Qt.ShiftModifier);
            compare(rowOf(focused()).label, "Top clearance");
            keyClick(Qt.Key_Tab);
            compare(focused(), searchInput());
            keyClick(Qt.Key_Tab);
            compare(focused(), sidebarList());
        }

        function test_sidebarArrowsSwitchSectionsAtOnce() {
            sidebarList().forceActiveFocus();
            keyClick(Qt.Key_Down);
            compare(canvas.section, "behavior");
            compare(focused(), sidebarList());
            keyClick(Qt.Key_End);
            compare(canvas.section, "updates");
            keyClick(Qt.Key_Down);
            compare(canvas.section, "updates");
            keyClick(Qt.Key_Home);
            compare(canvas.section, "appearance");
            keyClick(Qt.Key_Up);
            compare(canvas.section, "appearance");
            // Space and Return keep the section, the focus and the scroll
            keyClick(Qt.Key_Space);
            keyClick(Qt.Key_Return);
            compare(canvas.section, "appearance");
            compare(focused(), sidebarList());
            // a click focuses the list, and the ring waits for a key
            mouseClick(sidebar, 60, 160 + 36 * 1 + 16);
            compare(canvas.section, "layout");
            compare(focused(), sidebarList());
            verify(!Settings.KeyFocus.visible);
        }

        function test_ringsFollowTheLastInput() {
            const toggle = row("Automatically resize to fit");
            // a click focuses the row, through the press catcher, ring hidden
            mouseClick(toggle, 20, toggle.height / 2);
            compare(focused(), toggle);
            compare(last(), JSON.stringify(["commit", "auto_fit_icons", false]));
            const ring = ringOf(toggle);
            verify(!ring.visible);
            // a key shows it, and acts
            keyClick(Qt.Key_Space);
            verify(ring.visible);
            compare(commits().length, 2);
            // a press elsewhere hides it again
            mousePress(sidebar, 120, sidebar.height - 80);
            mouseRelease(sidebar, 120, sidebar.height - 80);
            verify(!Settings.KeyFocus.visible);
            verify(!ring.visible);
        }

        function test_toggleRowTakesSpaceAndReturn() {
            const toggle = row("Automatically resize to fit");
            toggle.forceActiveFocus();
            keyClick(Qt.Key_Space);
            compare(last(), JSON.stringify(["commit", "auto_fit_icons", false]));
            keyClick(Qt.Key_Return);
            keyClick(Qt.Key_Enter);
            compare(commits().length, 3);
        }

        function test_sliderKeysStepAndCommitEach() {
            const slider = find(row("Icon size"), item => item.objectName === "valueSlider");
            slider.forceActiveFocus();
            // a preview and its commit per key, as WebKit's input and change
            keyClick(Qt.Key_Right);
            compare(JSON.stringify(canvas.channel.log),
                    JSON.stringify([["preview", "icon_size", 61], ["commit", "icon_size", 61]]));
            // a tenth of 24..96, the ends
            keyClick(Qt.Key_PageUp);
            compare(last(), JSON.stringify(["commit", "icon_size", 68]));
            keyClick(Qt.Key_End);
            compare(last(), JSON.stringify(["commit", "icon_size", 96]));
            keyClick(Qt.Key_Home);
            compare(last(), JSON.stringify(["commit", "icon_size", 24]));
            // Escape right after a step has nothing left to lose
            keyClick(Qt.Key_Escape);
            compare(canvas.escapes, 1);
            compare(commits().length, 4);
            // at an end the arrow is still the slider's: the column stays
            const count = canvas.channel.log.length;
            keyClick(Qt.Key_Down);
            wait(80);
            compare(pane.flickable.contentY, 0);
            compare(canvas.channel.log.length, count);
        }

        function test_valueFieldStepsAndEscapesInOrder() {
            const field = fieldOf(row("Icon size"));
            field.forceActiveFocus();
            keyClick(Qt.Key_Up);
            compare(last(), JSON.stringify(["preview", "icon_size", 61]));
            // the step is not committed yet: Escape cancels it, and stays
            keyClick(Qt.Key_Escape);
            compare(last(), JSON.stringify(["preview", "icon_size", 60]));
            compare(canvas.escapes, 0);
            compare(focused(), field);
            wait(300);
            compare(commits().length, 0);
            // nothing left to cancel: Escape goes on to the window
            keyClick(Qt.Key_Escape);
            compare(canvas.escapes, 1);

            // typed text, Return settles it and keeps the field
            field.selectAll();
            keyClick(Qt.Key_7);
            keyClick(Qt.Key_0);
            keyClick(Qt.Key_Return);
            compare(last(), JSON.stringify(["commit", "icon_size", 70]));
            compare(focused(), field);
            // typed text again: Escape restores, and only the next one closes
            keyClick(Qt.Key_5);
            keyClick(Qt.Key_Escape);
            compare(canvas.escapes, 1);
            keyClick(Qt.Key_Escape);
            compare(canvas.escapes, 2);
        }

        function test_tabThroughAValueFieldCommitsNothing() {
            for (let i = 0; i < 8; i++) keyClick(Qt.Key_Tab);
            wait(300);
            compare(commits().length, 0);
        }

        function test_popupMenuFromTheKeyboard() {
            canvas.section = "behavior";
            const button = find(row("Launch animation"), item => item.toggle !== undefined && item.options !== undefined);
            button.forceActiveFocus();
            keyClick(Qt.Key_Space);
            verify(Settings.Overlays.open);
            const menu = Settings.Overlays.current;
            compare(focused(), menu);
            compare(menu.highlighted, "a");
            keyClick(Qt.Key_Down);
            compare(menu.highlighted, "c");
            // Tab and other keys do nothing while it is open
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_PageDown);
            compare(focused(), menu);
            compare(pane.flickable.contentY, 0);
            // type-select by label
            keyClick(Qt.Key_M);
            compare(menu.highlighted, "m");
            keyClick(Qt.Key_Return);
            verify(!Settings.Overlays.open);
            compare(focused(), button);
            compare(last(), JSON.stringify(["commit", "launch_animation", "m"]));

            // Down opens too; Escape closes without choosing
            const count = canvas.channel.log.length;
            keyClick(Qt.Key_Down);
            verify(Settings.Overlays.open);
            keyClick(Qt.Key_Down);
            keyClick(Qt.Key_Escape);
            verify(!Settings.Overlays.open);
            compare(focused(), button);
            compare(canvas.channel.log.length, count);
            compare(canvas.escapes, 0);
        }

        function test_pickerKeepsTabAndHandsFocusBack() {
            canvas.section = "files";
            const well = pane.page.well;
            spy.target = well;
            spy.signalName = "commit";
            well.forceActiveFocus();
            keyClick(Qt.Key_Return);
            verify(Settings.Overlays.open);
            const picker = Settings.Overlays.current;
            compare(focused().objectName, "saturationField");
            // field, hue, hex, 14 presets, and round again
            keyClick(Qt.Key_Tab);
            verify(focused().hue !== undefined);
            keyClick(Qt.Key_Tab);
            verify(isField(focused()));
            for (let i = 0; i < 14; i++) {
                keyClick(Qt.Key_Tab);
                verify(Settings.KeyFocus.within(focused(), picker));
            }
            compare(focused().parent.modelData, "#FF375F");
            // a preset's ring is its own colour at the accent ring's alpha
            const ring = ringOf(focused());
            verify(ring.visible);
            verify(Qt.colorEqual(ring.color, Qt.rgba(1, 0x37 / 255, 0x5F / 255, 0.22)));
            keyClick(Qt.Key_Tab);
            compare(focused().objectName, "saturationField");
            keyClick(Qt.Key_Tab, Qt.ShiftModifier);
            compare(focused().parent.modelData, "#FF375F");
            // black and graphite ring in white, at the same alpha
            for (let i = 0; i < 10; i++) keyClick(Qt.Key_Tab, Qt.ShiftModifier);
            compare(focused().parent.modelData, "#3A3A3C");
            verify(Qt.colorEqual(ringOf(focused()).color, Qt.rgba(1, 1, 1, 0.22)));
            keyClick(Qt.Key_Tab);
            compare(focused().parent.modelData, "#000000");
            verify(Qt.colorEqual(ringOf(focused()).color, Qt.rgba(1, 1, 1, 0.22)));
            for (let i = 0; i < 9; i++) keyClick(Qt.Key_Tab);
            compare(focused().parent.modelData, "#FF375F");
            // Space on a preset commits it
            keyClick(Qt.Key_Space);
            compare(spy.count, 1);
            compare(well.draft, "#FF375F");
            // Escape closes and focuses the well
            keyClick(Qt.Key_Escape);
            verify(!Settings.Overlays.open);
            compare(focused(), well);
            compare(canvas.escapes, 0);
            wait(150);

            // the hue's keys commit; Return closes, focus back on the well
            keyClick(Qt.Key_Space);
            verify(Settings.Overlays.open);
            keyClick(Qt.Key_Tab);
            const hue = well.hsv.h;
            keyClick(Qt.Key_Right);
            compare(well.hsv.h, hue + 1);
            compare(spy.count, 2);
            keyClick(Qt.Key_Return);
            verify(!Settings.Overlays.open);
            compare(focused(), well);
        }

        function test_columnScrollsByKeys() {
            const max = pane.maxScroll;
            verify(max > 2 * 40, "the page scrolls");
            // a page is more than Layout's overflow here
            keyClick(Qt.Key_PageDown);
            tryCompare(pane.flickable, "contentY", max, 2000);
            keyClick(Qt.Key_Home);
            tryCompare(pane.flickable, "contentY", 0, 2000);
            keyClick(Qt.Key_End);
            tryCompare(pane.flickable, "contentY", max, 2000);
            keyClick(Qt.Key_Space, Qt.ShiftModifier);
            tryCompare(pane.flickable, "contentY", 0, 2000);
            // from a focused toggle the arrows reach the column
            row("Automatically resize to fit").forceActiveFocus();
            keyClick(Qt.Key_Down);
            tryCompare(pane.flickable, "contentY", 40, 2000);
            // from the sidebar, Page Down does, and Space pages
            sidebarList().forceActiveFocus();
            keyClick(Qt.Key_PageDown);
            tryCompare(pane.flickable, "contentY", max, 2000);
            compare(canvas.section, "layout");
        }

        function test_tabRevealsWhatItFocuses() {
            keyClick(Qt.Key_Tab, Qt.ShiftModifier);
            const field = focused();
            compare(rowOf(field).label, "Top clearance");
            const shows = () => {
                const r = field.mapToItem(pane.flickable, 0, 0, field.width, field.height);
                return r.y >= 0 && r.y + r.height <= pane.flickable.height;
            };
            tryVerify(shows, 2000);
            // the search field, the section list, the first slider
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_Tab);
            compare(rowOf(focused()).label, "Icon size");
            tryCompare(pane.flickable, "contentY", 0, 2000);
        }

        function test_openOverlayDuringFocusReveal_data() {
            return [{ tag: "menu", picker: false }, { tag: "picker", picker: true }];
        }
        function test_openOverlayDuringFocusReveal(data) {
            canvas.section = "overlays";
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_Tab);
            if (data.picker) keyClick(Qt.Key_Tab);
            const control = data.picker ? pane.page.well : pane.page.button;
            compare(focused(), control);
            // Open immediately, before the scroll animation can finish.
            keyClick(Qt.Key_Space);
            verify(control.open);
            const y = pane.flickable.contentY;
            verify(y > 0);
            const rect = control.mapToItem(pane.flickable, 0, 0, control.width, control.height);
            verify(rect.y >= 0 && rect.y + rect.height <= pane.flickable.height,
                   "placement must use the revealed anchor");
            wait(150);
            verify(control.open, "remaining reveal frames must not dismiss the overlay");
            compare(pane.flickable.contentY, y);
            // User scrolling still dismisses an open overlay.
            mouseWheel(pane, 50, 120, 0, 120);
            tryVerify(() => !control.open, 1000);
        }

        function test_pointerOpenDuringWheelGlide_data() {
            return [{ tag: "menu", picker: false }, { tag: "picker", picker: true }];
        }
        function test_pointerOpenDuringWheelGlide(data) {
            canvas.section = "overlays";
            const control = data.picker ? pane.page.well : pane.page.button;
            verify(waitForRendering(control));
            pane.flickable.contentY = 1000;
            mouseWheel(pane, 50, 320, 0, -120);
            const y = pane.flickable.contentY;
            // Click while the wheel's target is still ahead of the viewport.
            mouseClick(control, control.width / 2, control.height / 2,
                       Qt.LeftButton, Qt.NoModifier, 0);
            verify(control.open);
            compare(pane.flickable.contentY, y, "a pointer open must stop in place");
            wait(150);
            verify(control.open);
            compare(pane.flickable.contentY, y, "the glide must stay stopped");
        }

        function test_wheelPassesThePressCatcher() {
            mouseWheel(pane, 300, 300, 0, -240);
            tryVerify(() => pane.flickable.contentY > 0, 2000);
        }

        // The Grid's scrolling (MomentumFlickable): a notch eases the Grid's
        // step and lands exactly; notches past the top stretch a rubber band
        // that springs back to the top.
        function test_wheelScrollsAsTheGridDoes() {
            const step = Qt.styleHints.wheelScrollLines * 24;
            verify(pane.maxScroll > step);
            mouseWheel(pane, 300, 300, 0, -120);
            verify(pane.flickable.moving);
            tryVerify(() => !pane.flickable.moving, 2000);
            compare(pane.flickable.contentY, step);
            let lowest = 0;
            const watch = () => { lowest = Math.min(lowest, pane.flickable.contentY); };
            pane.flickable.contentYChanged.connect(watch);
            for (let i = 0; i < 3; ++i) mouseWheel(pane, 300, 300, 0, 120);
            tryVerify(() => !pane.flickable.moving, 3000);
            pane.flickable.contentYChanged.disconnect(watch);
            verify(lowest < -5, "the band stretched to " + lowest);
            compare(pane.flickable.contentY, 0);
        }

        // Ctrl+wheel stays inert, as before.
        function test_controlWheelDoesNotScroll() {
            mouseWheel(pane, 300, 300, 0, -120, Qt.NoButton, Qt.ControlModifier);
            wait(100);
            compare(pane.flickable.contentY, 0);
            verify(!pane.flickable.moving);
        }

        function test_aDisabledStopHandsTabOn() {
            canvas.layoutBase = Object.assign({}, canvas.layout, { icon_size: 48 });
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_Tab);
            const reset = focused();
            compare(reset.icon, "rotate-ccw");
            verify(ringOf(reset).visible);
            keyClick(Qt.Key_Space);
            compare(last(), JSON.stringify(["commitPatch", {
                icon_size: 48, auto_fit_icons: true, max_zoom: 1.6, falloff_radius: 220, tile_gap: 8,
            }]));
            // the echo makes the group match: the reset turns off under focus
            canvas.layoutBase = canvas.layout;
            verify(!reset.enabled);
            tryVerify(() => focused() === shell, 1000);
            // Escape still reaches the shell, and Tab goes on after the reset
            keyClick(Qt.Key_Escape);
            compare(canvas.escapes, 1);
            keyClick(Qt.Key_Tab);
            compare(rowOf(focused()).label, "Icon size");
        }

        function test_aLinkRowNavigatesAndTabStartsOver() {
            canvas.section = "previews";
            const link = row("Popup timing…");
            link.forceActiveFocus();
            keyClick(Qt.Key_Return);
            compare(canvas.section, "behavior");
            // the row went with its page: Tab starts at the sidebar's first
            // stop, the search field
            keyClick(Qt.Key_Tab);
            compare(focused(), searchInput());
            // Escape from wherever focus fell still reaches the shell
            compare(canvas.escapes, 0);
        }

        function test_textFieldEscapeClearsFirst() {
            canvas.section = "files";
            const field = fieldOf(pane.page.field);
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_Tab);
            compare(focused(), field);
            keyClick("a");
            keyClick("b");
            compare(field.text, "ab");
            keyClick(Qt.Key_Up);
            compare(field.cursorPosition, 0);
            keyClick(Qt.Key_Down);
            compare(field.cursorPosition, 2);
            keyClick(Qt.Key_Escape);
            compare(field.text, "");
            compare(canvas.escapes, 0);
            compare(focused(), field);
            keyClick(Qt.Key_Escape);
            compare(canvas.escapes, 1);
        }

        function test_outlineStyleIsOneStopWithArrows() {
            canvas.section = "files";
            const outlineRow = pane.page.outlineRow;
            // the search field, the list, then the page's field, well, and
            // the chosen thumbnail only
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_Tab);
            keyClick(Qt.Key_Tab);
            const dual = focused();
            compare(dual.modelData.value, "dual");
            verify(ringOf(dual).visible);
            keyClick(Qt.Key_Right);
            compare(last(), JSON.stringify(["commit", "outline_style", "glass"]));
            compare(focused().modelData.value, "glass");
            // past the group: back to the sidebar's first stop, the other
            // thumbnail skipped
            keyClick(Qt.Key_Tab);
            compare(focused(), searchInput());
        }
    }
}
