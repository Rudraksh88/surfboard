import QtQuick
import QtTest
import "../sections" as Sections
import "../controls" as Controls

// Presets on a recording `send`: each action's message, the page's own state
// (the typed name, Include pins, the notice's fade) across echoes and a page
// made again, rows kept across echoes, and the subtitles in a pinned format.
Item {
    id: canvas
    width: 900
    height: 2000

    // LC_TIME en_IN's words, and a fixed clock
    readonly property var words: ({
        months: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec"],
        days: ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
        dayFirst: true,
    })
    readonly property real noon: new Date(2026, 7, 21, 12, 0, 0).getTime()
    function presets() {
        return [
            { name: "Badges", saved_ms: new Date(2026, 7, 20, 9).getTime(), version: "0.1.0" },
            { name: "Night", saved_ms: new Date(2026, 6, 3, 9).getTime(), version: "0.1.0" },
            { name: "Old", saved_ms: new Date(2025, 8, 29, 9).getTime(), version: "" },
        ];
    }

    Component {
        id: presetsComponent
        Sections.PresetsSection { width: 564; words: canvas.words; now: canvas.noon }
    }
    Component {
        id: literalTextComponent
        Controls.UiText { textFormat: Text.PlainText }
    }

    TestCase {
        name: "SettingsPresets"
        when: windowShown

        function find(item, test) {
            if (test(item)) return item;
            for (const child of item.children || []) {
                const found = find(child, test);
                if (found) return found;
            }
            return null;
        }
        function all(item, test, out) {
            const found = out || [];
            if (test(item)) found.push(item);
            for (const child of item.children || []) all(child, test, found);
            return found;
        }
        function button(item, text) {
            const found = find(item, child => child.text === text && child.clicked !== undefined && child.visible);
            verify(found !== null, text);
            return found;
        }
        function presetRow(section, name) {
            const found = find(section, item => item.label === name && item.leadWidth === 18);
            verify(found !== null, name);
            return found;
        }
        function presetRows(section) {
            return all(section, item => item.leadWidth === 18 && item.lead !== undefined);
        }
        function iconButtons(row) {
            return all(row, item => item.danger !== undefined && item.icon !== undefined);
        }
        function nameField(section) {
            return find(section, item => item.placeholder === "Preset name");
        }

        function page(props) {
            const sent = [];
            const section = createTemporaryObject(presetsComponent, canvas, Object.assign({
                presets: canvas.presets(),
                presetsDir: "~/.config/surfboard/presets",
                activePreset: "Night",
                changed: false,
            }, props || {}));
            verify(section !== null);
            section.send.connect(message => sent.push(JSON.parse(JSON.stringify(message))));
            // the subtitles' clock: a list from the host reads Date.now()
            section.now = canvas.noon;
            verify(waitForRendering(section));
            return [section, sent];
        }

        function test_baselineAndRows() {
            const [section] = page();
            const baseline = find(section, item => item.label === "Night" && item.leadWidth === 0);
            verify(baseline !== null);
            compare(baseline.hint, "Current settings match this baseline");
            compare(presetRows(section).map(row => row.label).join(), "Badges,Night,Old");
            compare(presetRow(section, "Badges").hint, "Saved yesterday · v0.1.0");
            compare(presetRow(section, "Night").hint, "Active");
            compare(presetRow(section, "Old").hint, "Saved 29 Sept 2025");
            verify(!button(presetRow(section, "Night"), "Load").enabled, "active and unchanged");
            verify(button(presetRow(section, "Badges"), "Load").enabled);
            section.changed = true;
            compare(presetRow(section, "Night").hint, "Active · modified");
            compare(baseline.hint, "Current settings contain changes");
            verify(button(presetRow(section, "Night"), "Load").enabled);
            section.activePreset = null;
            verify(find(section, item => item.label === "Factory defaults") !== null);
            compare(find(section, item => item.title === "Saved presets").count, "3");
        }

        function test_presetNamesRenderLiterally_data() {
            return [
                { tag: "line break", name: "Work<br>Night" },
                { tag: "formatting", name: "<b>Night</b>" },
                { tag: "entity", name: "<b>A &amp; B</b>" },
            ];
        }
        function test_presetNamesRenderLiterally(data) {
            const [section, sent] = page({
                presets: [{ name: data.name, version: "0.1.0", saved_ms: canvas.noon }],
                activePreset: data.name,
                changed: true,
            });
            // Both the current baseline and the saved row must display the
            // name as Svelte did, not interpret it as formatting or entities.
            const labels = all(section, item => item.text === data.name && item.lineBox !== undefined);
            compare(labels.length, 2);
            for (const label of labels) {
                const literal = createTemporaryObject(literalTextComponent, canvas, {
                    text: data.name, font: label.font, lineBox: label.lineBox, width: label.width,
                });
                verify(literal !== null);
                compare(label.implicitWidth, literal.implicitWidth, "literal name width");
                compare(label.contentHeight, literal.contentHeight, "literal name height");
            }
            // Rendering must not escape or otherwise change the host's name.
            mouseClick(button(presetRow(section, data.name), "Load"));
            nameField(section).text = data.name;
            mouseClick(button(section, "Save preset"));
            compare(JSON.stringify(sent), JSON.stringify([
                { type: "loadpreset", name: data.name },
                { type: "savepreset", name: data.name },
            ]));
        }

        function test_baselineMarkCrossfades() {
            const [section] = page();
            const check = find(section, item => item.name === "check-match");
            compare(check.opacity, 1);
            section.changed = true;
            // the dot fades in over 150 ms, the check out over 200 ms
            tryCompare(check, "visible", false, 1000);
            const dot = check.parent.children[0];
            compare(dot.opacity, 1);
            section.changed = false;
            tryCompare(dot, "visible", false, 1000);
            compare(check.opacity, 1);
        }

        function test_rowActionsAndIncludePins() {
            const [section, sent] = page();
            mouseClick(button(presetRow(section, "Badges"), "Load"));
            const [exportBadges, deleteBadges] = iconButtons(presetRow(section, "Badges"));
            mouseClick(exportBadges);
            mouseClick(deleteBadges);
            mouseClick(button(section, "Export…"));
            mouseClick(find(section, item => item.label === "Include pins"));
            verify(section.includePins);
            mouseClick(exportBadges);
            mouseClick(button(section, "Export…"));
            mouseClick(button(section, "Restore defaults"));
            mouseClick(button(section, "Import preset…"));
            mouseClick(find(section, item => item.tip === "Re-read the presets folder"));
            compare(JSON.stringify(sent), JSON.stringify([
                { type: "loadpreset", name: "Badges" },
                { type: "exportpreset", name: "Badges", include_pins: false },
                { type: "deletepreset", name: "Badges" },
                { type: "exportpreset", include_pins: false },
                { type: "exportpreset", name: "Badges", include_pins: true },
                { type: "exportpreset", include_pins: true },
                { type: "loaddefaults" },
                { type: "importpreset" },
                { type: "rescanpresets" },
            ]));
            // the active, unchanged preset's Load does nothing
            mouseClick(button(presetRow(section, "Night"), "Load"));
            compare(sent.length, 9);
        }

        function test_saveTrimsClearsAndIgnoresBlank() {
            const [section, sent] = page();
            const field = nameField(section);
            const save = button(section, "Save preset");
            verify(!save.enabled);
            mouseClick(field.input);
            keyClick(Qt.Key_Space);
            verify(!save.enabled, "a blank name");
            keyClick(Qt.Key_Return);
            compare(sent.length, 0);
            field.text = "  Night two ";
            verify(save.enabled);
            mouseClick(save);
            compare(JSON.stringify(sent), JSON.stringify([{ type: "savepreset", name: "Night two" }]));
            compare(field.text, "");
            verify(!save.enabled);
            // Enter saves; a second Enter finds the field empty
            mouseClick(field.input);
            keyClick(Qt.Key_W);
            keyClick(Qt.Key_Return);
            keyClick(Qt.Key_Return);
            compare(sent.length, 2);
            compare(sent[1].name, "w");
            field.text = "x".repeat(60);
            compare(field.text.length, 48);
        }

        function test_localStateSurvivesEchoes() {
            const [section, sent] = page();
            const rows = presetRows(section);
            const field = nameField(section);
            field.text = "Draft";
            mouseClick(find(section, item => item.label === "Include pins"));
            // a host echo: new objects, the same names, a new baseline state
            section.presets = canvas.presets();
            section.changed = true;
            section.activePreset = "Badges";
            section.notice = { tone: "ok", text: "Exported to ~/x.json" };
            const after = presetRows(section);
            compare(after.length, rows.length);
            for (let i = 0; i < after.length; i++) verify(after[i] === rows[i], "row " + i + " remade");
            compare(field.text, "Draft");
            verify(section.includePins);
            compare(presetRow(section, "Badges").hint, "Active · modified");
            compare(sent.length, 0);
        }

        function test_aPageMadeAgainStartsFresh() {
            let [section] = page();
            nameField(section).text = "Draft";
            mouseClick(find(section, item => item.label === "Include pins"));
            section.destroy();
            wait(0);
            [section] = page();
            compare(nameField(section).text, "");
            verify(!section.includePins);
        }

        function test_listChangesRemakeRowsAndEmptyState() {
            const [section] = page();
            const empty = find(section, item => item.text === "No saved presets yet");
            verify(!empty.parent.visible);
            section.presets = canvas.presets().slice(1);
            compare(presetRows(section).map(row => row.label).join(), "Night,Old");
            compare(find(section, item => item.title === "Saved presets").count, "2");
            section.presets = [];
            compare(presetRows(section).length, 0);
            verify(empty.parent.visible);
            compare(find(section, item => item.title === "Saved presets").count, "0");
        }

        function test_footnoteNamesTheFolder() {
            const [section] = page({ presetsDir: "~/a & <b>" });
            const block = find(section, item => item.title === "Saved presets");
            verify(block.footnote.indexOf("~/a &amp; &lt;b&gt;") > 0);
            compare(block.footnoteFormat, Text.RichText);
            verify(find(block, item => item.rich === true && item.textFormat === Text.RichText) !== null,
                   "the formatted footnote explicitly keeps rich text");
            section.presetsDir = "";
            verify(block.footnote.indexOf("Each one is a file") < 0);
        }

        function test_noticeFadesAndElidesInTheMiddle() {
            const [section] = page();
            const line = find(section, item => item.shown !== undefined && item.parts !== undefined);
            verify(!line.visible);
            const long = "Exported with 12 pins to ~/Downloads/" + "deep/".repeat(40) + "Current settings.json";
            section.notice = { tone: "ok", text: long };
            tryCompare(line, "opacity", 1, 1000);
            verify(line.visible);
            const head = Array.from(line.children).find(child => child.text === line.parts.head);
            const tail = Array.from(line.children).find(child => child.text === "/Current settings.json");
            verify(head !== undefined && tail !== undefined);
            verify(head.truncated, "the head ellipsizes");
            verify(!tail.truncated);
            compare(tail.x + tail.width, line.width - 3);
            // the notice clears: it fades with its last text, then leaves
            section.notice = null;
            compare(line.shown.text, long);
            tryCompare(line, "visible", false, 1000);
            // a new one mid-fade comes back with the new text
            section.notice = { tone: "error", text: "That file could not be read." };
            tryCompare(line, "opacity", 1, 1000);
            section.notice = null;
            wait(80);
            section.notice = { tone: "ok", text: "Exported to ~/b.json" };
            tryCompare(line, "opacity", 1, 1000);
            compare(line.shown.text, "Exported to ~/b.json");
            compare(String(tail.color), String(Qt.rgba(1, 1, 1, 0.55)));
        }
    }
}
