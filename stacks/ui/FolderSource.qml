import QtQuick
import Quickshell
import Quickshell.Io

Item {
    id: root
    property string folder: ""
    property string query: ""
    property int limit: 50
    property int generation: 0
    property bool pending: false
    property bool busy: false
    property bool selected: false
    property string error: ""
    property string folderUri: ""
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
        rows.clear();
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
    function start() {
        pending = false;
        worker.command = ["python3", Quickshell.env("SURFBOARD_STACK_BACKEND"), folder,
            "--limit", String(limit), "--query", query, "--generation", String(generation)];
        if (Quickshell.env("SURFBOARD_STACK_CACHE"))
            worker.command = worker.command.concat(["--cache", Quickshell.env("SURFBOARD_STACK_CACHE")]);
        worker.running = true;
        timeout.restart();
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
            for (const item of message.items) rows.append(item);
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
                root.error = "The folder request did not finish.";
            }
        }
    }
    Timer {
        id: timeout
        interval: 30000
        onTriggered: {
            root.cancel();
            root.error = "The folder is taking too long to respond.";
        }
    }
}
