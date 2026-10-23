import QtQuick
import Quickshell
import Quickshell.Io

Item {
    id: root
    property string folder: ""
    property string query: ""
    property int limit: 50
    // The pin's Sort by (the adapter's --sort): name, added, modified,
    // created or kind; the first `limit` entries in that order.
    property string sort: "modified"
    // The sort's order turned round (the adapter's --reverse).
    property bool reversed: false
    property int generation: 0
    // Grid: keep the current rows until a replacement selection arrives, then
    // update them in place (see applySelection), so a filter typed and cleared
    // again rebuilds nothing. Fan reads rows by index once per slot and needs
    // the rows cleared and refilled instead.
    property bool incremental: false
    // Settings → Stacks → Video previews, passed to the adapter per request.
    // A change drops video previews already shown: an unchanged file keeps its
    // preview across refreshes (applySelection), and the adapter no longer
    // sends one that is now off or over the limit.
    property bool videoPreviews: true
    property real videoLimit: 500000000 // bytes; 0 has no limit
    // Settings → Stacks → Preview cache, per request (--cache-mib).
    property int cacheMib: 64
    onVideoPreviewsChanged: dropVideoPreviews()
    onVideoLimitChanged: dropVideoPreviews()
    property bool pending: false
    property bool busy: false
    property bool selected: false
    property string error: ""
    // Set by each selection; a folder that cannot be listed has none, so the
    // Grid's folder button never opens the previous folder instead.
    property string folderUri: ""
    onFolderChanged: folderUri = ""
    // Totals over every match of the current query (not just the selection):
    // visible entries scanned, matches, folders among them, bytes of files.
    property int entries: 0
    property int matches: 0
    property int directories: 0
    property real bytes: 0
    property alias model: rows
    signal selectionReady()
    ListModel { id: rows }

    function refresh() {
        generation++;
        pending = true;
        selected = false;
        error = "";
        busy = true;
        if (!incremental) rows.clear();
        if (worker.running) worker.running = false;
        else start();
    }
    function cancel() {
        generation++;
        pending = false;
        busy = false;
        worker.running = false;
        timeout.stop();
    }
    function command() {
        let command = [Quickshell.env("SURFBOARD_STACK_BACKEND"), folder,
            "--limit", String(limit), "--query", query, "--sort", sort, "--generation", String(generation),
            "--video-limit", String(Math.max(0, Math.round(videoLimit))),
            "--cache-mib", String(Math.max(1, cacheMib))];
        if (!videoPreviews) command.push("--no-video-previews");
        if (reversed) command.push("--reverse");
        if (Quickshell.env("SURFBOARD_STACK_CACHE"))
            command = command.concat(["--cache", Quickshell.env("SURFBOARD_STACK_CACHE")]);
        return command;
    }
    function start() {
        pending = false;
        worker.command = command();
        worker.running = true;
        timeout.restart();
    }
    function dropVideoPreviews() {
        for (let i = 0; i < rows.count; i++) {
            const row = rows.get(i);
            if (row.preview && String(row.mime).startsWith("video/")) rows.setProperty(i, "preview", "");
        }
    }
    // Turn the current rows into `items` with as few changes as possible: rows
    // for files still selected are kept (and moved into order), so their
    // delegates survive; only new files are inserted. An unchanged file keeps
    // its decoded preview; the adapter re-sends cache hits by id anyway.
    function applySelection(items) {
        const wanted = new Set(items.map(item => item.id));
        for (let i = rows.count - 1; i >= 0; i--)
            if (!wanted.has(rows.get(i).id)) rows.remove(i);
        for (let i = 0; i < items.length; i++) {
            const item = items[i];
            let at = -1;
            for (let j = i; j < rows.count; j++)
                if (rows.get(j).id === item.id) { at = j; break; }
            if (at < 0) { rows.insert(i, item); continue; }
            if (at !== i) rows.move(at, i, 1);
            const row = rows.get(i);
            const unchanged = row.mtime_ns === item.mtime_ns && row.size === item.size;
            for (const key in item) {
                if (key === "preview" && unchanged && row.preview) continue;
                if (row[key] !== item[key]) rows.setProperty(i, key, item[key]);
            }
        }
    }
    function receive(line) {
        let message;
        try { message = JSON.parse(line); } catch (_) { return; }
        if (message.generation !== generation) return;
        if (message.type === "selection") {
            folderUri = message.uri;
            entries = message.entries;
            matches = message.matches;
            directories = message.directories || 0;
            bytes = message.bytes || 0;
            if (incremental) applySelection(message.items);
            else for (const item of message.items) rows.append(item);
            selected = true;
            console.log("Stack selection:", rows.count, "of", message.entries, "in", message.elapsed_ms, "ms");
            selectionReady();
        } else if (message.type === "preview") {
            for (let i = 0; i < rows.count; i++) {
                if (rows.get(i).id === message.id) {
                    rows.setProperty(i, "preview", message.uri);
                    break;
                }
            }
        } else if (message.type === "error") {
            if (incremental) rows.clear();
            error = message.message;
            busy = false;
        } else if (message.type === "done") {
            busy = false;
            timeout.stop();
            console.log("Stack previews:", message.hits, "hits,", message.generated, "generated");
        }
    }
    Process {
        id: worker
        stdout: SplitParser { onRead: data => root.receive(data) }
        stderr: SplitParser { onRead: data => console.warn("Folder adapter:", data) }
        onExited: (exitCode, exitStatus) => {
            timeout.stop();
            if (root.pending) root.start();
            else if (root.busy) {
                root.busy = false;
                root.error = "This folder couldn't be read.";
            }
        }
    }
    Timer {
        id: timeout
        interval: 30000
        onTriggered: {
            root.cancel();
            root.error = "This folder is taking too long to respond.";
        }
    }
}
