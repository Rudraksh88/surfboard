import QtQuick
import QtTest
import ".." as Settings
import "../sections" as Sections
import "../lib/settings-channel.mjs" as Channel

// The real sections and patch channel with canonical echoes, including echoes
// whose numeric value is unchanged. The frame clock and echo delivery can be
// held independently so pending edits do not get hidden by a fast test host.
Item {
    id: canvas
    width: 900
    height: 1800
    property int escapes: 0
    Keys.onEscapePressed: escapes += 1

    readonly property var layout: ({
        auto_fit_icons: true, bottom_padding: 16, falloff_radius: 220, floating_margin: 4,
        icon_size: 60, indicator_offset: 6, indicator_size: 5, max_zoom: 1.6,
        reserved_top_clearance: 4, side_padding: 12, tile_gap: 8, top_padding: 12,
    })
    readonly property var visibility: ({
        animation_ms: 300, dodge_gap_px: 0, edge_sensitivity_px: 1, edge_span_dynamic: true,
        edge_span_px: 1360, hide_delay_ms: 0, mode: "dodge_windows", reveal_delay_ms: 0,
        settings_reveal: false,
    })
    readonly property var behavior: ({
        current_desktop_only: true, hover_delay_ms: 0, launch_animation: "a",
        thumbnail_dwell_ms: 350, thumbnail_grace_ms: 250, tooltip_enabled: true,
        tooltip_offset_px: -4, visibility: visibility,
    })
    readonly property var previews: ({ panel_padding: 12, thumbnail_height: 210, thumbnail_width: 333, tile_gap: 16 })

    Component { id: layoutComponent; Sections.LayoutSection { width: 550 } }
    Component { id: behaviorComponent; Sections.BehaviorSection { width: 550; dockMode: "floating"; baselineDockMode: "floating" } }
    Component { id: previewsComponent; Sections.PreviewsSection { width: 550 } }
    Settings.FocusKeeper { anchors.fill: parent; fallback: canvas }

    TestCase {
        name: "SettingsEdits"
        when: windowShown

        function init() {
            canvas.escapes = 0;
            canvas.forceActiveFocus();
            Settings.KeyFocus.pressed();
        }

        function find(item, predicate) {
            if (predicate(item)) return item;
            for (const child of item.children || []) {
                const found = find(child, predicate);
                if (found) return found;
            }
            return null;
        }
        function row(section, label) {
            const found = find(section, item => item.label === label && item.sendCommit !== undefined);
            verify(found !== null, label);
            return found;
        }
        function group(section, title) {
            const found = find(section, item => item.title === title && item.resettable !== undefined);
            verify(found !== null, title);
            return found;
        }
        function field(row) {
            const found = find(row, item => item.input !== undefined);
            verify(found !== null, "stepper field");
            return found;
        }
        function step(row) {
            const input = field(row);
            mouseClick(input, input.width - 10, 6);
        }

        function echoingChannel(section, key, holdEcho) {
            let state = section[key];
            const messages = [];
            const echoes = [];
            let frames = {};
            let nextFrame = 0;
            const clone = value => JSON.parse(JSON.stringify(value));
            const channel = Channel.createPatchChannel(message => {
                messages.push(message);
                const next = Object.assign({}, state, message.patch);
                if (message.patch.visibility)
                    next.visibility = Object.assign({}, state.visibility, message.patch.visibility);
                // The host normalization needed by these cases (config.rs):
                // whole icon pixels and the dependent indicator constraints.
                if (key === "layout") {
                    next.icon_size = Math.round(next.icon_size);
                    next.indicator_size = Math.max(2, Math.min(next.indicator_size, Math.min(12, next.bottom_padding)));
                    next.indicator_offset = Math.max(0, Math.min(next.indicator_offset, next.bottom_padding - next.indicator_size));
                }
                state = next;
                if (holdEcho) echoes.push(clone(state));
                else section[key] = clone(state);
            }, {
                previewType: "preview", commitType: "commit",
                schedule: callback => { frames[++nextFrame] = callback; return nextFrame; },
                cancel: id => { delete frames[id]; },
            });
            return {
                channel: channel,
                messages: messages,
                state: () => state,
                frame: () => {
                    const batch = frames;
                    frames = {};
                    for (const id in batch) batch[id]();
                },
                echo: () => { while (echoes.length) section[key] = echoes.shift(); },
            };
        }

        function page(key, changes, holdEcho) {
            const components = { layout: layoutComponent, behavior: behaviorComponent, previews: previewsComponent };
            const props = { base: canvas[key] };
            props[key] = Object.assign({}, canvas[key], changes || {});
            const section = createTemporaryObject(components[key], canvas, props);
            verify(section !== null);
            const host = echoingChannel(section, key, holdEcho === true);
            section.channel = host.channel;
            verify(waitForRendering(section));
            return { section: section, host: host };
        }

        function test_resetWinsOverPendingEdit_data() {
            return [
                { tag: "Icons", key: "layout", changes: { icon_size: 58 }, row: "Icon size", group: "Icons", field: "icon_size", value: 60 },
                { tag: "Visibility", key: "behavior", changes: { visibility: Object.assign({}, canvas.visibility, { animation_ms: 280 }) },
                  row: "Slide duration", group: "Visibility", field: "visibility", value: canvas.visibility },
                { tag: "Popup size", key: "previews", changes: { thumbnail_width: 300 }, row: "Thumbnail width", group: "Popup size", field: "thumbnail_width", value: 333 },
                { tag: "programmatic reset", key: "layout", changes: { icon_size: 58 }, row: "Icon size", group: "Icons", field: "icon_size", value: 60, direct: true },
            ];
        }
        function test_resetWinsOverPendingEdit(data) {
            const fixture = page(data.key, data.changes);
            const control = row(fixture.section, data.row);
            step(control);
            fixture.host.frame();
            verify(control.editing);
            const target = group(fixture.section, data.group);
            if (data.direct) target.reset();
            else {
                const button = find(target, item => item.tip !== undefined && item.clicked !== undefined);
                verify(button !== null && button.enabled);
                mouseClick(button);
            }
            compare(JSON.stringify(fixture.host.state()[data.field]), JSON.stringify(data.value));
            const count = fixture.host.messages.length;
            wait(300);
            compare(fixture.host.messages.length, count, "an old edit must not commit after reset");
            compare(JSON.stringify(fixture.host.state()[data.field]), JSON.stringify(data.value));
            verify(!control.editing);
        }

        function test_changedDotWinsOverPendingEdit() {
            const fixture = page("layout", { icon_size: 58 });
            const control = row(fixture.section, "Icon size");
            const dot = find(control, item => item.restore !== undefined && item.restorable === true);
            verify(dot !== null);
            tryCompare(dot, "visible", true);
            step(control);
            fixture.host.frame();
            mouseClick(dot, 3, 3);
            compare(fixture.host.state().icon_size, 60);
            const count = fixture.host.messages.length;
            wait(300);
            compare(fixture.host.messages.length, count);
            compare(control.draft, 60);
        }

        function test_resetOnlyCancelsItsOwnGroup() {
            const fixture = page("layout", { icon_size: 58, floating_margin: 8 });
            const margin = row(fixture.section, "Floating margin");
            step(margin);
            fixture.host.frame();
            group(fixture.section, "Icons").reset();
            verify(margin.editing, "another group's unfinished edit must survive");
            wait(300);
            compare(fixture.host.state().icon_size, 60);
            compare(fixture.host.state().floating_margin, 9);
            verify(!margin.editing);
        }

        function test_coupledIndicatorClamp_data() {
            return [
                { tag: "smaller maximum", padding: 16, offset: 7, result: 7 },
                { tag: "collapsed range", padding: 9, offset: 0, result: 0 },
            ];
        }
        function test_coupledIndicatorClamp(data) {
            const fixture = page("layout", { bottom_padding: data.padding, indicator_size: 8, indicator_offset: data.offset });
            const offset = row(fixture.section, "Indicator offset");
            step(offset);
            fixture.host.frame();
            step(row(fixture.section, "Indicator size"));
            fixture.host.frame();
            compare(fixture.host.state().indicator_offset, data.result);
            wait(300);
            compare(offset.draft, data.result, "the display must agree with the canonical clamp");
            compare(offset.value, data.result);
            compare(offset.collapsed, data.result === 0);
        }

        function test_echoCanNormalizeToTheUnchangedValue() {
            const fixture = page("layout");
            const control = row(fixture.section, "Icon size");
            const input = field(control).input;
            mouseClick(input);
            keyClick(Qt.Key_A, Qt.ControlModifier);
            for (const key of [Qt.Key_6, Qt.Key_0, Qt.Key_Period, Qt.Key_4]) keyClick(key);
            fixture.host.frame();
            compare(control.draft, 60.4);
            compare(control.value, 60);
            keyClick(Qt.Key_Return);
            compare(fixture.host.state().icon_size, 60);
            compare(control.draft, 60, "the same canonical number still has to replace the draft");
            compare(input.text, "60");
        }

        function test_keyboardStepAfterDelayedResetEcho() {
            const fixture = page("layout", { icon_size: 58 }, true);
            const reset = find(group(fixture.section, "Icons"), item => item.icon === "rotate-ccw" && item.clicked !== undefined);
            reset.forceActiveFocus();
            keyClick(Qt.Key_Space);
            compare(fixture.host.state().icon_size, 60);
            compare(fixture.section.layout.icon_size, 58, "reset echo is still in transit");
            keyClick(Qt.Key_Tab);
            compare(canvas.Window.activeFocusItem.objectName, "valueSlider");
            keyClick(Qt.Key_Tab);
            const control = row(fixture.section, "Icon size");
            const input = field(control).input;
            compare(canvas.Window.activeFocusItem, input);
            fixture.host.echo();
            compare(input.text, "60", "focus alone must not hold back the reset echo");
            compare(input.selectedText, "60", "the reset echo must keep Tab's select-all");
            keyClick(Qt.Key_Up);
            fixture.host.frame();
            compare(fixture.host.state().icon_size, 61);
        }

        function test_untouchedEchoKeepsFullSelection_data() {
            return [
                { tag: "whole value", key: "icon_size", label: "Icon size", before: 58, after: 60, selection: "all", keys: [Qt.Key_7, Qt.Key_0], typed: "70" },
                { tag: "longer value", key: "indicator_offset", label: "Indicator offset", before: 6, after: 10, selection: "all", keys: [Qt.Key_7], typed: "7" },
                { tag: "partial selection", key: "icon_size", label: "Icon size", before: 58, after: 60, selection: "partial" },
                { tag: "deliberate cursor", key: "icon_size", label: "Icon size", before: 58, after: 60, selection: "cursor" },
            ];
        }
        function test_untouchedEchoKeepsFullSelection(data) {
            const changes = {};
            changes[data.key] = data.before;
            const fixture = page("layout", changes, true);
            const control = row(fixture.section, data.label);
            const input = field(control).input;
            input.forceActiveFocus();
            if (data.selection === "all") input.selectAll();
            else if (data.selection === "partial") input.select(0, 1);
            else input.cursorPosition = 1;
            // Another action completes while this untouched field has focus.
            fixture.host.channel.commit(data.key, data.after);
            fixture.host.echo();
            compare(input.text, String(data.after));
            verify(!control.editing);
            if (data.selection === "all") {
                compare(input.selectedText, input.text);
                for (const key of data.keys) keyClick(key);
                compare(input.text, data.typed, "typing replaces the new canonical value");
                fixture.host.frame();
                compare(fixture.host.state()[data.key], Number(data.typed));
            } else {
                verify(input.selectedText !== input.text, "an echo must not introduce select-all");
            }
        }

        function test_numberEscapeWithCanonicalEcho_data() {
            return [
                { tag: "queued step", typed: false, sent: false },
                { tag: "echoed step", typed: false, sent: true },
                { tag: "queued typing", typed: true, sent: false },
                { tag: "echoed typing", typed: true, sent: true },
            ];
        }
        function test_numberEscapeWithCanonicalEcho(data) {
            const fixture = page("layout");
            const control = row(fixture.section, "Icon size");
            const input = field(control).input;
            input.forceActiveFocus();
            if (data.typed) {
                input.selectAll();
                keyClick(Qt.Key_7);
                keyClick(Qt.Key_0);
            } else {
                keyClick(Qt.Key_Up);
                keyClick(Qt.Key_Up);
            }
            if (data.sent) fixture.host.frame();
            keyClick(Qt.Key_Escape);
            fixture.host.frame();
            compare(canvas.escapes, 0);
            compare(canvas.Window.activeFocusItem, input);
            compare(input.text, "60");
            compare(fixture.host.state().icon_size, 60);
            wait(300);
            compare(fixture.host.messages.filter(message => message.type === "commit").length, 0);
            keyClick(Qt.Key_Escape);
            compare(canvas.escapes, 1, "only the next Escape reaches the window");
        }

        function test_incompleteNumber_data() {
            return [
                { tag: "empty Escape", minus: false, finish: Qt.Key_Escape },
                { tag: "minus Escape", minus: true, finish: Qt.Key_Escape },
                { tag: "preview then empty Escape", minus: false, finish: Qt.Key_Escape, preview: true },
                { tag: "preview then minus Escape", minus: true, finish: Qt.Key_Escape, preview: true },
                { tag: "empty Return", minus: false, finish: Qt.Key_Return, preview: true },
                { tag: "minus blur", minus: true, finish: Qt.Key_Tab, preview: true },
            ];
        }
        function test_incompleteNumber(data) {
            const fixture = page("layout");
            const control = row(fixture.section, "Icon size");
            const input = field(control).input;
            input.forceActiveFocus();
            if (data.preview) {
                input.selectAll();
                keyClick(Qt.Key_7);
                keyClick(Qt.Key_0);
                fixture.host.frame();
                compare(fixture.host.state().icon_size, 70);
            }
            input.selectAll();
            keyClick(data.minus ? Qt.Key_Minus : Qt.Key_Backspace);
            compare(input.text, data.minus ? "-" : "");
            keyClick(data.finish);
            fixture.host.frame();
            compare(canvas.escapes, 0);
            compare(input.text, "60");
            compare(fixture.host.state().icon_size, 60, "an invalid edit must also undo its earlier previews");
            compare(fixture.host.messages.filter(message => message.type === "commit").length, 0);
        }

        function test_newEditAfterCommitGetsANewRollbackValue_data() {
            return [{ tag: "Return", idle: false }, { tag: "idle", idle: true }];
        }
        function test_newEditAfterCommitGetsANewRollbackValue(data) {
            const fixture = page("layout");
            const input = field(row(fixture.section, "Icon size")).input;
            input.forceActiveFocus();
            keyClick(Qt.Key_Up);
            if (data.idle) wait(300);
            else keyClick(Qt.Key_Return);
            compare(fixture.host.state().icon_size, 61);
            keyClick(Qt.Key_Up);
            fixture.host.frame();
            compare(fixture.host.state().icon_size, 62);
            keyClick(Qt.Key_Escape);
            fixture.host.frame();
            compare(fixture.host.state().icon_size, 61);
            compare(input.text, "61");
        }

        function test_typingReplacesTheStepTimer() {
            const fixture = page("layout");
            const input = field(row(fixture.section, "Icon size")).input;
            input.forceActiveFocus();
            keyClick(Qt.Key_Up);
            input.selectAll();
            keyClick(Qt.Key_7);
            keyClick(Qt.Key_0);
            fixture.host.frame();
            wait(300);
            compare(fixture.host.messages.filter(message => message.type === "commit").length, 0);
            keyClick(Qt.Key_Escape);
            fixture.host.frame();
            compare(fixture.host.state().icon_size, 60);
        }

        function test_visibilityEditsBeforeEcho_data() {
            return [ { tag: "commits", commit: true }, { tag: "coalesced previews", commit: false } ];
        }
        function test_visibilityEditsBeforeEcho(data) {
            const fixture = page("behavior", null, true);
            const reveal = row(fixture.section, "Reveal delay");
            const hide = row(fixture.section, "Hide delay");
            reveal.schedule(25);
            if (data.commit) reveal.commitSlider();
            hide.schedule(25);
            if (data.commit) hide.commitSlider();
            else fixture.host.frame();
            compare(fixture.host.state().visibility.reveal_delay_ms, 25);
            compare(fixture.host.state().visibility.hide_delay_ms, 25);
            fixture.host.echo();
            compare(fixture.section.visibility.reveal_delay_ms, 25);
            compare(fixture.section.visibility.hide_delay_ms, 25);
        }
    }
}
