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
}
