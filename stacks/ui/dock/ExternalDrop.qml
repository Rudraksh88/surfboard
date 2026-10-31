// Files dragged onto the dock from elsewhere (docs/qml-dock-parity.md section
// 16): the row opens a slot where the drop would land and holds it until the
// pins the host creates arrive. Qt hands over the drag's whole URI list, so
// the host's GDK file-list workaround (src/drop_files.rs, for WebKit hiding
// it) passes these through as they are.
import QtQuick

DropArea {
    id: drop
    required property var dock
    required property var tileSet
    required property var magnifier
    required property var popups

    // The page's dropActive: a drag is over the dock (the slot shows its mark).
    property bool active: false

    onEntered: drag => {
        drag.accept(Qt.CopyAction);
        active = true;
        // A drag makes no pointer crossings: tell the host's visibility logic,
        // which holds an auto-hidden dock up meanwhile.
        dock.send({ type: "surfacedrag", inside: true });
        popups.dismiss();
        magnifier.freeze(true);
        tileSet.openGap(dock.dropIndex(drag.x));
        dock.publish();
    }
    onPositionChanged: drag => {
        drag.accept(Qt.CopyAction);
        tileSet.openGap(dock.dropIndex(drag.x));
    }
    onExited: {
        active = false;
        dock.send({ type: "surfacedrag", inside: false });
        tileSet.closeGap();
    }
    onDropped: event => {
        active = false;
        dock.send({ type: "surfacedrag", inside: false });
        const x = event.x;
        // Hover waits for the real pinned tile to replace the slot.
        magnifier.seedAfterDrag(x);
        const uris = uriList(event);
        if (uris.length === 0) {
            tileSet.closeGap();
            return;
        }
        event.accept(Qt.CopyAction);
        tileSet.beginDropSettle(x);
        dock.send({ type: "pindrop", uris: uris, at: dock.dropIndex(x) });
    }

    // Every URI the drag carries; else those in its text or HTML (App.svelte
    // extractUris).
    function uriList(event) {
        const out = [];
        for (const url of event.urls || []) {
            const text = String(url);
            if (text && !out.includes(text)) out.push(text);
        }
        if (out.length) return out;
        const text = (event.hasText ? event.text : "") + "\n" + (event.hasHtml ? event.html : "");
        for (const line of text.split(/\r?\n/)) {
            const s = line.trim();
            if (s && !s.startsWith("#") && /^[a-z][a-z0-9+.-]*:\/\//i.test(s) && !out.includes(s)) out.push(s);
        }
        const re = /file:\/\/[^"'\s<>)]+/gi;
        let m;
        while ((m = re.exec(text))) if (!out.includes(m[0])) out.push(m[0]);
        return out;
    }
}
