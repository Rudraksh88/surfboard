import QtQuick
import QtTest
import "../sections" as Sections

// Layout, Behavior and Window previews on a recording channel: what each row
// and group reset sends, and which rows show for which settings.
Item {
    id: canvas
    width: 900
    height: 2400

    readonly property var visibility: ({
        animation_ms: 280, dodge_gap_px: 0, edge_sensitivity_px: 1, edge_span_dynamic: true,
        edge_span_px: 1360, hide_delay_ms: 0, mode: "dodge_windows", reveal_delay_ms: 0,
        settings_reveal: false,
    })
    function behavior(changes) {
        const next = {
            current_desktop_only: true, hover_delay_ms: 0, launch_animation: "a",
            thumbnail_dwell_ms: 350, thumbnail_grace_ms: 250, tooltip_enabled: true,
            tooltip_offset_px: -4, visibility: Object.assign({}, visibility),
        };
        return Object.assign(next, changes || {});
    }
    readonly property var layout: ({
        auto_fit_icons: true, bottom_padding: 16, falloff_radius: 220, floating_margin: 4,
        icon_size: 60, indicator_offset: 6, indicator_size: 5, max_zoom: 1.6,
        reserved_top_clearance: 4, side_padding: 12, tile_gap: 8, top_padding: 12,
    })
    readonly property var previews: ({ panel_padding: 12, thumbnail_height: 210, thumbnail_width: 333, tile_gap: 16 })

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

    Component {
        id: behaviorComponent
        Sections.BehaviorSection { width: 550 }
    }
    Component {
        id: layoutComponent
        Sections.LayoutSection { width: 550 }
    }
    Component {
        id: previewsComponent
        Sections.PreviewsSection { width: 550 }
    }

    TestCase {
        name: "SettingsSections"
        when: windowShown

        SignalSpy { id: spy }

        function cleanup() {
            spy.target = null;
            spy.signalName = "";
            spy.clear();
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
        function shown(section) {
            const labels = [];
            const walk = item => {
                if (item.label !== undefined && item.sendCommit !== undefined && item.visible) labels.push(item.label);
                const kids = item.children || [];
                for (let i = 0; i < kids.length; i++) walk(kids[i]);
            };
            walk(section);
            return labels;
        }

        function behaviorSection(changes, dockMode) {
            const channel = recorder();
            const section = createTemporaryObject(behaviorComponent, canvas, {
                behavior: canvas.behavior(changes),
                base: canvas.behavior({ visibility: Object.assign({}, canvas.visibility, { animation_ms: 300 }) }),
                channel: channel,
                dockMode: dockMode || "floating",
                baselineDockMode: "floating",
            });
            verify(section !== null);
            verify(waitForRendering(section));
            // the log is read through our reference: the property holds a copy
            return [section, channel.log];
        }

        function test_visibilityRowsSendSparseFieldPatches() {
            const [section, log] = behaviorSection();
            const slide = row(section, "Slide duration");
            verify(slide.changed);
            slide.schedule(500);
            tryCompare(log, "length", 2);
            compare(JSON.stringify(log[0]), JSON.stringify(["preview", "visibility", "animation_ms", 500]));
            compare(JSON.stringify(log[1]), JSON.stringify(["commit", "visibility", "animation_ms", 500]));
            row(section, "Behavior mode").sendCommit("auto_hide");
            compare(JSON.stringify(log[2]), JSON.stringify(["commit", "visibility", "mode", "auto_hide"]));
        }

        function test_visibilityRowsFollowTheMode_data() {
            return [
                { tag: "dodge", mode: "dodge_windows", dynamic: true,
                  rows: ["Behavior mode", "Match dock width", "Edge sensitivity", "Reveal delay", "Hide delay",
                         "Dodge clearance", "Slide duration", "Show while tuning"] },
                { tag: "auto hide, fixed span", mode: "auto_hide", dynamic: false,
                  rows: ["Behavior mode", "Match dock width", "Edge span", "Edge sensitivity", "Reveal delay",
                         "Hide delay", "Slide duration", "Show while tuning"] },
                { tag: "always visible", mode: "always_visible", dynamic: false, rows: ["Behavior mode"] },
            ];
        }
        function test_visibilityRowsFollowTheMode(data) {
            const visibility = Object.assign({}, canvas.visibility, { mode: data.mode, edge_span_dynamic: data.dynamic });
            const [section] = behaviorSection({ visibility: visibility });
            const labels = shown(group(section, "Visibility"));
            compare(labels.join(", "), data.rows.join(", "));
        }

        function test_visibilityReset() {
            const [section, log] = behaviorSection();
            const reset = group(section, "Visibility");
            verify(reset.resettable);
            reset.reset();
            compare(log.length, 1);
            compare(log[0][0], "commitPatch");
            compare(log[0][1].visibility.animation_ms, 300);
            compare(Object.keys(log[0][1]).join(), "visibility");
        }

        function test_dockGroupReset() {
            const [section, log] = behaviorSection({ launch_animation: "c" }, "docked");
            spy.target = section;
            spy.signalName = "dockModeChosen";
            const dock = group(section, "Dock");
            verify(dock.resettable);
            dock.reset();
            compare(log.length, 1);
            compare(log[0][1].launch_animation, "a");
            compare(spy.count, 1);
            compare(spy.signalArguments[0][0], "floating");
        }

        function test_dockStyleIsAMessage() {
            const [section, log] = behaviorSection(null, "docked");
            spy.target = section;
            spy.signalName = "dockModeChosen";
            const style = row(section, "Dock style");
            verify(style.changed);
            compare(style.current, "docked");
            // the changed dot's restore goes the same way
            style.sendCommit("floating");
            compare(spy.count, 1);
            compare(spy.signalArguments[0][0], "floating");
            compare(log.length, 0);
            // launch animation only: no dock mode message
            spy.clear();
            const [dockOnly, dockLog] = behaviorSection({ launch_animation: "m" });
            spy.target = dockOnly;
            group(dockOnly, "Dock").reset();
            compare(spy.count, 0);
            compare(dockLog[0][1].launch_animation, "a");
        }

        function test_timingAndWindowsResets() {
            const [section, log] = behaviorSection({ hover_delay_ms: 120, current_desktop_only: false });
            group(section, "Timing").reset();
            group(section, "Windows").reset();
            compare(JSON.stringify(log[0][1]), JSON.stringify({ hover_delay_ms: 0, thumbnail_dwell_ms: 350, thumbnail_grace_ms: 250 }));
            compare(JSON.stringify(log[1][1]), JSON.stringify({ current_desktop_only: true }));
        }

        function test_layoutGroupResetCommitsBaselineValues() {
            const channel = recorder();
            const section = createTemporaryObject(layoutComponent, canvas, {
                layout: Object.assign({}, canvas.layout, { icon_size: 58, max_zoom: 2 }),
                base: canvas.layout,
                channel: channel,
            });
            verify(waitForRendering(section));
            verify(group(section, "Icons").resettable);
            verify(!group(section, "Plate padding").resettable);
            verify(!group(section, "Screen placement").resettable);
            group(section, "Icons").reset();
            compare(channel.log.length, 1);
            compare(channel.log[0][0], "commitPatch");
            const patch = channel.log[0][1];
            compare(Object.keys(patch).sort().join(),
                    ["auto_fit_icons", "falloff_radius", "icon_size", "max_zoom", "tile_gap"].join());
            compare(patch.icon_size, 60);
            compare(patch.max_zoom, 1.6);
            row(section, "Icon size").sendCommit(64);
            compare(JSON.stringify(channel.log[1]), JSON.stringify(["commit", "icon_size", 64]));
        }

        function test_indicatorRangesFollowBottomPadding() {
            const section = createTemporaryObject(layoutComponent, canvas, {
                layout: Object.assign({}, canvas.layout, { bottom_padding: 8, indicator_size: 8, indicator_offset: 0 }),
                base: canvas.layout,
                channel: recorder(),
            });
            verify(waitForRendering(section));
            compare(row(section, "Indicator size").max, 8);
            const offset = row(section, "Indicator offset");
            compare(offset.max, 0);
            verify(offset.collapsed);
        }

        function test_previews() {
            const channel = recorder();
            const section = createTemporaryObject(previewsComponent, canvas, {
                previews: Object.assign({}, canvas.previews, { tile_gap: 20 }),
                base: canvas.previews,
                channel: channel,
                single: true,
                baselineSingle: false,
            });
            verify(waitForRendering(section));
            const single = row(section, "Single-window previews");
            verify(single.checked);
            verify(single.changed);
            spy.target = section;
            spy.signalName = "singleChosen";
            mouseClick(single);
            compare(spy.count, 1);
            compare(spy.signalArguments[0][0], false);
            group(section, "Window previews").reset();
            compare(spy.count, 2);
            compare(spy.signalArguments[1][0], false);
            compare(channel.log.length, 0);

            group(section, "Popup size").reset();
            compare(JSON.stringify(channel.log[0]), JSON.stringify(["commitPatch",
                { thumbnail_width: 333, thumbnail_height: 210, tile_gap: 16, panel_padding: 12 }]));

            spy.clear();
            spy.signalName = "navigate";
            const link = row(section, "Popup timing…");
            verify(!link.changed);
            mouseClick(link);
            compare(spy.count, 1);
            compare(spy.signalArguments[0][0], "behavior");
        }

        function test_popup_appearance() {
            const plate = { outline_style: "glass", background_color: "#000000", background_opacity: 0.3,
                radius: 32, blur_radius: 32, k: 0.757, glass_outer_plus_darker: true };
            const matching = Object.assign({}, canvas.previews, { corner_radius: 10 });
            const channel = recorder();
            const section = createTemporaryObject(previewsComponent, canvas, {
                previews: matching, base: matching, basePlate: plate, channel: channel,
            });
            verify(waitForRendering(section));
            const appearance = group(section, "Popup appearance");
            verify(!appearance.resettable);
            // Matching: the popup's own radius and the switch, no glass rows.
            let labels = shown(section);
            verify(labels.indexOf("Corner radius") >= 0);
            verify(labels.indexOf("Match dock plate") >= 0);
            verify(labels.indexOf("Background opacity") < 0);
            const toggle = row(section, "Match dock plate");
            verify(toggle.checked);
            mouseClick(toggle);
            compare(JSON.stringify(channel.log[0]), JSON.stringify(["commit", "match_plate", false]));
            row(section, "Corner radius").sendCommit(14);
            compare(JSON.stringify(channel.log[1]), JSON.stringify(["commit", "corner_radius", 14]));

            // Its own glass: the plate's rows, one corner radius (the
            // popup's), no blur radius, edits under "glass".
            section.previews = Object.assign({}, matching, {
                glass: Object.assign({}, plate, { background_opacity: 0.6 }),
            });
            verify(waitForRendering(section));
            labels = shown(section);
            verify(labels.indexOf("Background opacity") >= 0);
            compare(labels.filter(label => label === "Corner radius").length, 1);
            verify(labels.indexOf("Blur radius") < 0);
            verify(!row(section, "Match dock plate").checked);
            const opacity = row(section, "Background opacity");
            verify(opacity.changed);
            opacity.sendCommit(0.5);
            compare(JSON.stringify(channel.log[2]), JSON.stringify(["commit", "glass", "background_opacity", 0.5]));
            verify(appearance.resettable);
            appearance.reset();
            compare(JSON.stringify(channel.log[3]), JSON.stringify(["reset", { target: "appearance" }]));
        }
    }
}
