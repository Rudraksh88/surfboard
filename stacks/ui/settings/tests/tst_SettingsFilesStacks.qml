import QtQuick
import QtTest
import "../sections" as Sections
import "../lib/settings-channel.mjs" as Channel

// Files and menus and Stacks on a recording channel: what each row, rule and
// group reset sends, which rows show, and that the rule rows are kept (not
// remade) while values and the search change.
Item {
    id: canvas
    width: 900
    height: 3200

    readonly property var glass: ({
        background_color: "#000000", background_opacity: 0.3, blur_radius: 32, glass_deep_depth: 26,
        glass_deep_light: 0.07, glass_outer_center_strength: 0.45, glass_outer_corner_reach: 0.3,
        glass_outer_opacity: 0.48, glass_outer_plus_darker: true, glass_outer_width: 1, glass_rim_depth: 1.6,
        glass_rim_light: 0.322, inner_outline_color: "#FFFFFF", k: 0.757, outer_outline_color: "#121212",
        outline_style: "glass", radius: 32,
    })
    function stacks(grid, video) {
        return {
            cache: { preview_mib: 64 }, fan: { bend: 100 },
            grid: Object.assign({ glass: null, selection: "white", selection_color: "#067CE2", selection_opacity: 1 }, grid || {}),
            new_pins: { fan_limit: 8, grid_limit: 50, sort: "modified", view: "fan" },
            thumbnails: { corner_radius: 0, frame_color: "#FFFFFF", frame_opacity: 0.7, frame_width: 2, shadow: true },
            video: Object.assign({ enabled: true, max_source_mb: 500 }, video || {}),
        };
    }
    readonly property var catalog: [
        { app_id: "org.kde.konsole", name: "Konsole", icon: null },
        { app_id: "firefox", name: "Firefox", icon: null },
        { app_id: "kitty", name: "kitty", icon: null },
    ]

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
        id: filesComponent
        Sections.FilesSection { width: 550 }
    }
    Component {
        id: stacksComponent
        Sections.StacksSection { width: 550 }
    }

    TestCase {
        name: "SettingsFilesStacks"
        when: windowShown

        SignalSpy { id: spy }

        function cleanup() {
            spy.target = null;
            spy.signalName = "";
            spy.clear();
        }

        function find(item, test) {
            if (test(item)) return item;
            for (const child of item.children || []) {
                const found = find(child, test);
                if (found) return found;
            }
            return null;
        }
        function all(item, test, into) {
            const found = into || [];
            if (test(item)) found.push(item);
            for (const child of item.children || []) all(child, test, found);
            return found;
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
        function rules(section) {
            return all(section, item => item.application !== undefined && item.chosen !== undefined);
        }
        function rule(section, appId) {
            const found = rules(section).find(item => item.application.app_id === appId);
            verify(found !== undefined, appId);
            return found;
        }
        function args(index) {
            return JSON.stringify(Array.from(spy.signalArguments[index]));
        }
        function shownIds(section) {
            return rules(section).filter(rule => rule.visible).map(rule => rule.application.app_id);
        }

        function filesSection(recent, baseRecent, menus, baseMenus) {
            const channel = recorder();
            const section = createTemporaryObject(filesComponent, canvas, {
                recentFiles: recent || { app_overrides: {}, enabled: true, limit: 10 },
                baseRecent: baseRecent || { app_overrides: {}, enabled: true, limit: 10 },
                menus: menus || { arrows: true, media_controls: true, places_and_devices: true },
                baseMenus: baseMenus || { arrows: true, media_controls: true, places_and_devices: true },
                catalog: canvas.catalog,
                channel: channel,
            });
            verify(section !== null);
            verify(waitForRendering(section));
            // the log is read through our reference: the property holds a copy
            return [section, channel.log];
        }

        function test_recentAndMenuRows() {
            const [section, log] = filesSection({ app_overrides: {}, enabled: true, limit: 6 }, null,
                                                { arrows: false, media_controls: true, places_and_devices: false });
            mouseClick(row(section, "Show Recent Files"));
            compare(JSON.stringify(log[0]), JSON.stringify(["commit", "recent_enabled", false]));
            mouseClick(row(section, "Places and devices"));
            compare(JSON.stringify(log[1]), JSON.stringify(["commit", "places_and_devices", true]));
            verify(row(section, "Items per application").changed);
            verify(!row(section, "Media controls").changed);
            group(section, "Recent files").reset();
            compare(JSON.stringify(log[2]), JSON.stringify(["commitPatch", { recent_enabled: true, recent_limit: 10 }]));
            group(section, "Context menus").reset();
            compare(JSON.stringify(log[3]), JSON.stringify(["commitPatch", { arrows: true, media_controls: true, places_and_devices: true }]));
        }

        function test_menuDefaultsWhenFieldsAreMissing() {
            const [section, log] = filesSection(null, { app_overrides: {}, limit: 10 }, null, {});
            // the page's defaults: Recent Files, media and places on, arrows off
            verify(group(section, "Context menus").resettable, "arrows on differs from the default off");
            group(section, "Context menus").reset();
            compare(JSON.stringify(log[0][1]), JSON.stringify({ arrows: false, media_controls: true, places_and_devices: true }));
            verify(!group(section, "Recent files").resettable);
        }

        function test_ruleRowsAndSearch() {
            const [section] = filesSection({ app_overrides: { "org.custom.app": true, firefox: false }, enabled: true, limit: 10 },
                                           { app_overrides: { "zed.dev": false }, enabled: true, limit: 10 });
            compare(group(section, "Per-app Recent Files").note, "2 rules");
            // The native test runner pins en_US collation for this order.
            compare(shownIds(section).join(), ["firefox", "kitty", "org.kde.konsole", "org.custom.app", "zed.dev"].join());
            const firefox = rule(section, "firefox");
            compare(firefox.mode, "off");
            verify(firefox.changed);
            verify(!rule(section, "kitty").changed);
            verify(rule(section, "zed.dev").changed, "a baseline rule the config dropped");
            const search = find(section, item => item.placeholder === "Search apps");
            search.text = " KO ";
            compare(shownIds(section).join(), "org.kde.konsole");
            const empty = find(section, item => item.text === "No matching applications");
            verify(!empty.parent.visible);
            search.text = "nothing";
            compare(shownIds(section).length, 0);
            verify(empty.parent.visible);
        }

        function test_ruleChoicesAndAdd() {
            const [section] = filesSection();
            spy.target = section;
            spy.signalName = "overrideChosen";
            const kitty = rules(section).find(rule => rule.application.app_id === "kitty");
            kitty.chosen("on");
            kitty.chosen("auto");
            compare(spy.count, 2);
            compare(args(0), JSON.stringify(["kitty", true]));
            compare(args(1), JSON.stringify(["kitty", null]));
            const search = find(section, item => item.placeholder === "Search apps");
            const id = find(section, item => item.placeholder === "Add desktop app id");
            search.text = "zzz";
            mouseClick(id.input);
            keyClick(Qt.Key_Space);
            keyClick(Qt.Key_Return);
            compare(spy.count, 2, "a blank id adds nothing");
            id.text = " org.example.App ";
            mouseClick(find(section, item => item.text === "Add" && item.clicked !== undefined));
            compare(spy.count, 3);
            compare(args(2), JSON.stringify(["org.example.App", true]));
            compare(id.text, "");
            compare(search.text, "");
        }

        function test_ruleRowsAreKeptAcrossEchoes() {
            const [section] = filesSection();
            const before = rules(section);
            section.recentFiles = { app_overrides: { kitty: false }, enabled: true, limit: 10 };
            const after = rules(section);
            compare(after.length, before.length);
            for (let i = 0; i < after.length; i++) verify(after[i] === before[i], "row " + i + " remade");
            compare(after.find(rule => rule.application.app_id === "kitty").mode, "off");
            // a rule for an app outside the catalog adds a row
            section.recentFiles = { app_overrides: { kitty: false, "org.new.app": true }, enabled: true, limit: 10 };
            compare(rules(section).length, before.length + 1);
        }

        function stacksSection(grid, video, baseGrid) {
            const channel = recorder();
            const section = createTemporaryObject(stacksComponent, canvas, {
                stacks: canvas.stacks(grid, video),
                base: canvas.stacks(baseGrid),
                basePlate: canvas.glass,
                channel: channel,
            });
            verify(section !== null);
            verify(waitForRendering(section));
            return [section, channel.log];
        }

        function test_matchDockPlate() {
            const [section, log] = stacksSection();
            const match = row(section, "Match dock plate");
            verify(match.checked);
            verify(!match.changed);
            verify(!row(section, "Squircle character").visible, "the glass rows show only with the Grid's own glass");
            mouseClick(match);
            compare(JSON.stringify(log[0]), JSON.stringify(["commit", "grid", "match_plate", false]));

            const [own, ownLog] = stacksSection({ glass: Object.assign({}, canvas.glass, { radius: 40 }) });
            const ownMatch = row(own, "Match dock plate");
            verify(!ownMatch.checked);
            verify(ownMatch.changed);
            const radius = row(own, "Corner radius");
            verify(radius.visible);
            verify(radius.changed, "compared with the baseline plate's glass");
            verify(!row(own, "Squircle character").changed);
            radius.sendCommit(32);
            compare(JSON.stringify(ownLog[0]), JSON.stringify(["commit", "grid", "glass", "radius", 32]));
        }

        // The real patch channel and canonical echoes, following the host's
        // copy/drop/edit rules in config/stacks.rs. Hold the frame to exercise
        // a glass preview folded into the matching commit as well.
        function echoingStacks(section) {
            let state = section.stacks;
            const messages = [];
            let frames = {};
            let nextFrame = 0;
            const channel = Channel.createPatchChannel(message => {
                messages.push(message);
                const next = Object.assign({}, state);
                for (const key in message.patch) {
                    const patch = message.patch[key];
                    const group = Object.assign({}, state[key]);
                    if (key === "grid") {
                        if (patch.match_plate === true) group.glass = null;
                        else if (patch.match_plate === false && group.glass === null)
                            group.glass = Object.assign({}, canvas.glass);
                        if (group.glass !== null && patch.glass)
                            group.glass = Object.assign({}, group.glass, patch.glass);
                    } else Object.assign(group, patch);
                    next[key] = group;
                }
                state = next;
                section.stacks = JSON.parse(JSON.stringify(state));
            }, {
                previewType: "stackspreview", commitType: "stackscommit",
                schedule: callback => { frames[++nextFrame] = callback; return nextFrame; },
                cancel: id => { delete frames[id]; },
            });
            section.channel = channel;
            return {
                messages: messages,
                state: () => state,
                frame: () => {
                    const batch = frames;
                    frames = {};
                    for (const id in batch) batch[id]();
                },
            };
        }

        function test_matchingCancelsDiscardedGlassEdit_data() {
            return [
                { tag: "matching, sent preview", recreate: false, frame: true },
                { tag: "matching, queued preview", recreate: false, frame: false },
                { tag: "fresh copy, sent preview", recreate: true, frame: true },
                { tag: "fresh copy, queued preview", recreate: true, frame: false },
            ];
        }
        function test_matchingCancelsDiscardedGlassEdit(data) {
            const [section] = stacksSection({ glass: Object.assign({}, canvas.glass, { radius: 40 }) });
            const host = echoingStacks(section);
            // Another group's pending edit must survive the mode change.
            row(section, "Curve").schedule(101);
            const radius = row(section, "Corner radius");
            const field = find(radius, item => item.input !== undefined);
            mouseClick(field, field.width - 10, 6);
            verify(radius.editing);
            if (data.frame) host.frame();
            const match = row(section, "Match dock plate");
            mouseClick(match);
            verify(host.state().grid.glass === null);
            if (data.recreate) {
                mouseClick(match);
                compare(host.state().grid.glass.radius, canvas.glass.radius);
            }
            const beforeIdle = host.messages.length;
            wait(300);
            // Only the Fan edit may commit after discarding the glass.
            compare(host.messages.length, beforeIdle + 1);
            compare(JSON.stringify(host.messages[beforeIdle].patch), JSON.stringify({ fan: { bend: 101 } }));
            verify(!radius.editing);
            compare(host.state().fan.bend, 101);
            if (data.recreate) compare(host.state().grid.glass.radius, canvas.glass.radius);
            else verify(host.state().grid.glass === null);
        }

        function test_selectionRows() {
            const [section] = stacksSection();
            verify(!row(section, "Custom color").visible);
            const [custom] = stacksSection({ selection: "custom" });
            verify(row(custom, "Custom color").visible);
            verify(row(custom, "Custom opacity").visible);
        }

        function test_videoSizeLimit() {
            const [section, log] = stacksSection(null, { max_source_mb: 750 });
            const limit = row(section, "Size limit");
            verify(limit.visible);
            compare(limit.current, 750);
            compare(limit.options.map(o => o.value).slice(0, 4).join(), "100,250,500,750");
            verify(limit.changed);
            limit.sendCommit("none");
            compare(JSON.stringify(log[0]), JSON.stringify(["commit", "video", "max_source_mb", null]));
            limit.sendCommit(500);
            compare(JSON.stringify(log[1]), JSON.stringify(["commit", "video", "max_source_mb", 500]));
            const [off] = stacksSection(null, { enabled: false });
            verify(!row(off, "Size limit").visible);
        }

        function test_groupResetsAreTargets() {
            const [section, log] = stacksSection();
            for (const title of ["Grid", "Thumbnails", "Video previews", "Fan", "New folders", "Preview cache"])
                group(section, title).reset();
            compare(log.map(entry => entry[1].target).join(), "grid,thumbnails,video,fan,new_pins,cache");
        }

        function test_cacheHintAndOptions() {
            const [section, log] = stacksSection();
            const cache = row(section, "Cache size");
            compare(cache.hint, "Keeps about 1,024 previews across folders");
            compare(cache.options.length, 8);
            cache.sendCommit(4096);
            compare(JSON.stringify(log[0]), JSON.stringify(["commit", "cache", "preview_mib", 4096]));
            compare(row(section, "Sorted by").options.map(o => o.value).join(), "name,added,modified,created,kind");
        }
    }
}
