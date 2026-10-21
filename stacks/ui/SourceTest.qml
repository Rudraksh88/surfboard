import QtQuick
import Quickshell

// Run with Quickshell --path, not qmltestrunner (Quickshell's types are static).
Scope {
    id: test
    property int round: 0
    FolderSource {
        id: source
        folder: Quickshell.env("SURFBOARD_STACK_TEST_FOLDER")
        limit: 1
        onSelectionReady: {
            if (test.round === 0) {
                if (model.count !== 1 || model.get(0).name !== "new.txt") Qt.exit(1);
                test.round = 1;
                replacement.start();
            } else {
                if (model.count !== 1 || model.get(0).name !== "old target.txt") Qt.exit(2);
                cancel();
                console.log("PASS: replacement request and stale-generation rejection");
                Qt.quit();
            }
        }
        onErrorChanged: if (error) { console.error(error); Qt.exit(3); }
        Component.onCompleted: refresh()
    }
    Timer {
        id: replacement
        interval: 1
        onTriggered: {
            const oldGeneration = source.generation;
            source.cancel(); // text changed, replacement debounce has not fired
            source.receive(JSON.stringify({type: "error", generation: oldGeneration, message: "stale during debounce"}));
            if (source.error) Qt.exit(4);
            source.query = "target";
            source.refresh();
            source.receive(JSON.stringify({type: "error", generation: oldGeneration, message: "stale"}));
            if (source.error) Qt.exit(4);
        }
    }
    Timer { interval: 5000; running: true; onTriggered: Qt.exit(5) }

    // The Grid's in-place updates, fed selections directly: delegates for
    // files that stay are the same objects afterwards, so a filter typed and
    // cleared rebuilds nothing.
    FolderSource { id: diff; incremental: true }
    Item {
        Repeater {
            id: cells
            model: diff.model
            delegate: Item { property string rowId: model.id }
        }
    }
    function record(name, mtime) {
        const uri = "file:///fixture/" + name;
        const mime = name.endsWith(".mp4") ? "video/mp4" : name.endsWith(".png") ? "image/png" : "text/plain";
        return {id: uri, uri: uri, path: "/fixture/" + name, name: name, directory: false, mime: mime,
            icon: "text-x-generic", preview: "", size: 1, mtime_ns: mtime || "1"};
    }
    function preview(name) {
        diff.receive(JSON.stringify({type: "preview", generation: diff.generation, id: "file:///fixture/" + name,
            uri: "file:///cache/" + name + ".png"}));
    }
    function select(names, changed) {
        diff.receive(JSON.stringify({type: "selection", generation: diff.generation, uri: "file:///fixture",
            matches: names.length, entries: names.length, directories: 0, bytes: names.length,
            items: names.map(name => record(name, changed === name ? "2" : "1"))}));
    }
    function check(condition, message) { if (!condition) { console.error("FAIL:", message); Qt.exit(6); } }
    Component.onCompleted: {
        select(["a", "b", "c", "d"]);
        const before = [0, 1, 2, 3].map(i => cells.itemAt(i));
        check(cells.count === 4 && before.every(item => item), "first selection creates its delegates");
        select(["a", "b", "c", "d"]);
        check([0, 1, 2, 3].every(i => cells.itemAt(i) === before[i]), "the same selection keeps every delegate");
        select(["c", "e", "a"]);
        check(cells.count === 3 && cells.itemAt(0) === before[2] && cells.itemAt(2) === before[0]
            && cells.itemAt(1).rowId === "file:///fixture/e", "a new order keeps survivors and adds only new files");
        diff.receive(JSON.stringify({type: "preview", generation: diff.generation, id: "file:///fixture/a",
            uri: "file:///cache/a.png"}));
        select(["c", "e", "a"]);
        check(diff.model.get(2).preview === "file:///cache/a.png", "an unchanged file keeps its preview");
        select(["c", "e", "a"], "a");
        check(diff.model.get(2).preview === "" && diff.model.get(2).mtime_ns === "2", "a changed file drops its preview");
        // Settings → Stacks → Video previews: the adapter gets them per
        // request, and a change drops video previews already shown, which an
        // unchanged file would otherwise keep.
        const command = diff.command();
        check(command.includes("--video-limit") && command[command.indexOf("--video-limit") + 1] === "500000000"
            && !command.includes("--no-video-previews"), "the adapter gets the default video limit");
        check(command[command.indexOf("--sort") + 1] === "modified", "the adapter sorts by Date Modified by default");
        diff.sort = "kind";
        check(diff.command()[diff.command().indexOf("--sort") + 1] === "kind", "the adapter gets the pin's sort");
        diff.sort = "modified";
        select(["clip.mp4", "photo.png"]);
        preview("clip.mp4");
        preview("photo.png");
        diff.videoPreviews = false;
        check(diff.model.get(0).preview === "" && diff.model.get(1).preview === "file:///cache/photo.png.png",
            "turning video previews off drops only video previews");
        check(diff.command().includes("--no-video-previews"), "the adapter is told to skip videos");
        diff.videoPreviews = true;
        preview("clip.mp4");
        diff.videoLimit = 0;
        check(diff.model.get(0).preview === "" && diff.command()[diff.command().indexOf("--video-limit") + 1] === "0",
            "a new size limit drops video previews and reaches the adapter (0: none)");
        console.log("PASS: in-place selection updates keep delegates");
    }
}
