import QtQuick
import QtTest
import "../sections" as Sections

// Advanced and Updates on a recording `send` and a fake clipboard: the
// messages, the status rows, Copy Diagnostics' and Copy Command's transient
// labels (repeated, failing, and with the page gone), and Check for Updates'
// checking state against fresh and missing host answers.
Item {
    id: canvas
    width: 900
    height: 1600

    readonly property var words: ({
        months: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec"],
        days: ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
        dayFirst: true,
    })
    readonly property var snapshot: ({
        revision: 4,
        config: { dock_mode: "floating", layout: { icon_size: 60 }, behavior: {}, window_previews: {}, menus: {}, recent_files: {} },
        surface_contract: { plate: { cubic_k: 0.757 }, settings: { cubic_k: 0.5523, width: 903, height: 995, radius: 20 }, tooltip: {} },
    })
    function updates(changes) {
        return Object.assign({
            version: "0.1.0", profile: "release", install: "pacman",
            built_ms: new Date(2026, 10, 3, 9, 5).getTime(),
            source: { path: "/src", head_hash: "50cc8c3", head_subject: "Keep it", head_ms: 0, dirty: false, build_behind: false },
        }, changes || {});
    }

    Component {
        id: advancedComponent
        Sections.AdvancedSection { width: 564 }
    }
    Component {
        id: updatesComponent
        Sections.UpdatesSection { width: 564; words: canvas.words }
    }

    TestCase {
        name: "SettingsAdvancedUpdates"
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
        function row(item, label) {
            const found = find(item, child => child.label === label && child.hint !== undefined);
            verify(found !== null, label);
            return found;
        }

        // a clipboard that records, and can refuse
        function clipboard() {
            const state = { texts: [], accept: true };
            state.copy = text => {
                if (!state.accept) return false;
                state.texts.push(text);
                return true;
            };
            return state;
        }
        function page(component, props) {
            const sent = [];
            const board = clipboard();
            const section = createTemporaryObject(component, canvas, Object.assign({ copyText: board.copy }, props || {}));
            verify(section !== null);
            section.send.connect(message => sent.push(JSON.parse(JSON.stringify(message))));
            verify(waitForRendering(section));
            return [section, sent, board];
        }

        function test_advancedMessagesAndStatus() {
            const [section, sent] = page(advancedComponent, { snapshot: canvas.snapshot, runtime: null });
            compare(row(section, "Blur preview").detail, "Checking…");
            compare(row(section, "Blur saved to KWin").status, "wait");
            compare(row(section, "Window preview helper").detail, "Missing");
            section.runtime = {
                live_preview: { state: "ready", detail: "accepted" },
                durable_sync: { state: "error", detail: "kwriteconfig6 exited with 1" },
                settings_surface_mask: true,
                thumbnail_renderer: true,
            };
            compare(row(section, "Blur preview").detail, "Working");
            compare(row(section, "Blur preview").hint, "Blur follows your edits as you make them");
            compare(row(section, "Blur saved to KWin").hint, "kwriteconfig6 exited with 1");
            compare(row(section, "Blur saved to KWin").detail, "Not working");
            compare(row(section, "Window preview helper").detail, "Installed");
            mouseClick(button(section, "Reload Dock UI"));
            mouseClick(button(section, "Restart Surfboard"));
            mouseClick(find(section, item => item.tip === "Reapply blur settings"));
            compare(JSON.stringify(sent), JSON.stringify([
                { type: "reloaddock" }, { type: "restartsurfboard" }, { type: "resyncbetterblur" },
            ]));
            // three equal cells
            const cells = all(section, item => item.padding === 8 && item.clicked !== undefined);
            compare(cells.length, 3);
            compare(cells[0].width, cells[2].width);
            compare(cells[2].x + cells[2].width, 562 - 10);
        }

        function test_copyDiagnostics() {
            const [section, sent, board] = page(advancedComponent, {
                snapshot: canvas.snapshot, runtime: { thumbnail_renderer: true }, windowWidth: 946, windowHeight: 988,
            });
            const copy = button(section, "Copy Diagnostics");
            mouseClick(copy);
            compare(copy.text, "Copied");
            compare(board.texts.length, 1);
            const payload = JSON.parse(board.texts[0]);
            compare(payload.revision, 4);
            compare(payload.surface_contract.settings.width, 946);
            compare(payload.surface_contract.settings.height, 988);
            compare(payload.surface_contract.settings.cubic_k, 0.5523);
            compare(payload.runtime.thumbnail_renderer, true);
            // a second copy restarts the 1.8 s label
            wait(1000);
            mouseClick(copy);
            wait(1000);
            compare(copy.text, "Copied");
            tryCompare(copy, "text", "Copy Diagnostics", 1500);
            board.accept = false;
            mouseClick(copy);
            compare(copy.text, "Copy Failed");
            tryCompare(copy, "text", "Copy Diagnostics", 2500);
            compare(sent.length, 0);
            // the page going away with the label up leaves nothing running
            board.accept = true;
            mouseClick(copy);
            section.destroy();
            wait(1900);
        }

        function test_updatesTextFollowsStatus() {
            const [section] = page(updatesComponent, { status: null });
            compare(row(section, "Checking build status…").hint, "Comparing the running build with the source tree");
            compare(row(section, "This build").hint, "…");
            compare(row(section, "Update from source").hint, "git pull && cd packaging && makepkg -fi");
            verify(!button(section, "Check for Updates").enabled, "no status yet");
            verify(find(section, item => item.text === "Version …") !== null);
            verify(find(section, item => item.text === "STABLE") !== null);
            section.status = canvas.updates();
            compare(row(section, "You're up to date").hint, "Surfboard 0.1.0 · source at 50cc8c3");
            compare(row(section, "This build").hint, "release · built 3 Nov, 09:05");
            verify(find(section, item => item.text === "Version 0.1.0") !== null);
            section.status = canvas.updates({ profile: "debug", install: "source" });
            verify(find(section, item => item.text === "DEV BUILD") !== null);
            compare(row(section, "Update from source").hint, "git pull && cargo build --release && scripts/install-desktop.sh release");
            const block = find(section, item => item.title === "Software update");
            verify(block.footnote.indexOf("re-wires its desktop entries") > 0);
            section.status = canvas.updates({ install: "aur", package: "surfboard-git", source: null });
            compare(row(section, "Installed from the AUR").hint, "Surfboard 0.1.0 · surfboard-git");
            compare(row(section, "Update from source").hint, "yay -S surfboard-git");
            verify(block.footnote.indexOf("The dock never checks the AUR") === 0);
            compare(find(section, item => item.title === "About").footnote,
                    "Rust · Qt Quick · Quickshell · GTK4. Open source — issues and pull requests welcome.");
        }

        function test_checkingEndsWithAnyFreshStatus() {
            const [section, sent] = page(updatesComponent, { status: canvas.updates() });
            const check = button(section, "Check for Updates");
            mouseClick(check);
            compare(check.text, "Checking…");
            verify(!check.enabled);
            mouseClick(check);
            compare(sent.length, 1, "disabled while checking");
            // the same answer again still ends it (a new object)
            section.status = canvas.updates();
            compare(check.text, "Check for Updates");
            verify(check.enabled);
            // no answer: it stays checking until the page is made again
            mouseClick(check);
            wait(300);
            compare(check.text, "Checking…");
            compare(JSON.stringify(sent), JSON.stringify([{ type: "checkupdates" }, { type: "checkupdates" }]));
            section.destroy();
            wait(0);
            const [again] = page(updatesComponent, { status: canvas.updates() });
            compare(button(again, "Check for Updates").enabled, true);
        }

        function test_failedCopyRetryClearsSuccess() {
            const [section, sent, board] = page(updatesComponent, { status: canvas.updates() });
            const copy = button(section, "Copy Command");
            mouseClick(copy);
            compare(copy.text, "Copied");
            board.accept = false;
            mouseClick(copy);
            compare(copy.text, "Copy Command", "the latest attempt failed");
            compare(copy.icon, "copy");
            compare(board.texts.length, 1);
            // A later success starts a fresh feedback interval.
            board.accept = true;
            mouseClick(copy);
            compare(copy.text, "Copied");
            compare(board.texts.length, 2);
            tryCompare(copy, "text", "Copy Command", 2500);
            compare(sent.length, 0);
        }

        function test_copyCommandAndLinks() {
            const [section, sent, board] = page(updatesComponent, { status: canvas.updates() });
            const copy = button(section, "Copy Command");
            mouseClick(copy);
            compare(board.texts.join(), "git pull && cd packaging && makepkg -fi");
            compare(copy.text, "Copied");
            compare(copy.icon, "check-copied");
            tryCompare(copy, "text", "Copy Command", 2500);
            compare(copy.icon, "copy");
            board.accept = false;
            mouseClick(copy);
            compare(copy.text, "Copy Command", "nothing was copied");
            mouseClick(button(section, "GitHub"));
            const opens = all(section, item => item.text === "Open" && item.clicked !== undefined);
            compare(opens.length, 2);
            mouseClick(opens[0]);
            mouseClick(opens[1]);
            compare(JSON.stringify(sent), JSON.stringify([
                { type: "openurl", url: "https://github.com/Rudraksh88" },
                { type: "openurl", url: "https://github.com/Rudraksh88/surfboard" },
                { type: "openurl", url: "https://github.com/Rudraksh88/surfboard/issues/new" },
            ]));
        }
    }
}
