import QtQuick
import Quickshell
import "surfaces"

// The Grid header's left half, after the user's mockup: the folder name in
// MacWhiteLabel's main style, the result count beside it while filtering, a
// spinner while work is pending, and a subtitle that cycles through folder
// facts on tap (or names the search). Baselines are relative to the panel's
// top edge: measured from the mockup at 1.5 scale, then tuned live.
Item {
    id: header
    property string folder: ""
    // A renamed pin's name, shown instead of the folder's.
    property string customTitle: ""
    property string query: ""
    property int shown: 0
    property int matches: 0
    property int directories: 0
    property real bytes: 0
    property bool ready: false
    property bool busy: false
    // Marked items in the Grid; two or more replace the subtitle.
    property int marked: 0
    // Subtitle mode; the shell keeps the user's last choice on disk. A tap
    // asks for the next one through modeChosen.
    property int mode: 0
    readonly property var modes: ["count", "kinds", "size", "path"]
    signal modeChosen(int mode)
    readonly property bool searching: query.length > 0
    // While a search runs, each keystroke drops `ready` until its results
    // arrive. Keep the last answer on screen meanwhile (the count stays, and
    // "No results" stays until results exist) instead of flickering per key.
    property bool searchCounted: false
    property bool searchEmpty: false
    function latchSearch() {
        if (!searching) { searchCounted = false; searchEmpty = false; }
        else if (ready) { searchCounted = true; searchEmpty = matches === 0; }
    }
    onSearchingChanged: latchSearch()
    onReadyChanged: latchSearch()
    onMatchesChanged: latchSearch()
    readonly property real titleBaseline: 39
    readonly property real subtitleBaseline: 61
    readonly property real spinnerSize: 15
    readonly property real spinnerGap: 10

    readonly property string title: customTitle || folder.split("/").filter(part => part.length).pop() || "/"
    function plural(n, one, many) { return n + " " + (n === 1 ? one : many); }
    readonly property int files: Math.max(0, matches - directories)
    readonly property string subtitle: {
        if (marked > 1) return qsTr("%1 selected").arg(marked);
        if (!ready && !searching) return "";
        if (searching)
            return searchEmpty ? qsTr("No results for ‘%1’").arg(query) : qsTr("Search Results for ‘%1’").arg(query);
        switch (modes[mode % modes.length]) {
        case "kinds": {
            const parts = [];
            if (files) parts.push(plural(files, qsTr("file"), qsTr("files")));
            if (directories) parts.push(plural(directories, qsTr("folder"), qsTr("folders")));
            return parts.length ? parts.join(", ") : qsTr("Empty folder");
        }
        case "size":
            return files ? qsTr("%1 in %2").arg(Qt.locale().formattedDataSize(bytes, 1, Locale.DataSizeIecFormat))
                .arg(plural(files, qsTr("file"), qsTr("files"))) : qsTr("No files");
        case "path": {
            const home = Quickshell.env("HOME");
            return home && (folder === home || folder.startsWith(home + "/")) ? "~" + folder.slice(home.length) : folder;
        }
        default:
            return shown < matches ? qsTr("Showing %1 of %2 items").arg(shown).arg(matches)
                : plural(matches, qsTr("item"), qsTr("items"));
        }
    }

    // Pending work shows the spinner only once it has lasted a moment, so a
    // warm opening does not flash it.
    property bool spinning: false
    onBusyChanged: busy ? spinnerDelay.restart() : (spinnerDelay.stop(), spinning = false)
    Timer { id: spinnerDelay; interval: 150; onTriggered: header.spinning = header.busy }

    MacWhiteLabel {
        id: titleLabel
        variant: "main"
        font.pixelSize: 15
        y: header.titleBaseline - baselineOffset
        width: Math.min(implicitWidth, Math.max(0, header.width - (count.visible ? count.implicitWidth + 8 : 0)
            - header.spinnerGap - header.spinnerSize))
        text: header.title
        elide: Text.ElideMiddle
    }
    MacWhiteLabel {
        id: count
        variant: "sub"
        font.pixelSize: 15
        x: titleLabel.width + 8
        y: header.titleBaseline - baselineOffset
        opacity: header.searching && header.searchCounted ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutQuad } }
        text: String(header.matches)
    }
    Spinner {
        size: header.spinnerSize
        x: (count.visible ? count.x + count.implicitWidth : titleLabel.width) + header.spinnerGap
        // Centred on the title's capitals.
        y: header.titleBaseline - titleLabel.font.pixelSize * 0.727 / 2 - size / 2
        // In the title's Mac white: its opacity over the spinner's matching
        // effect layer.
        opacity: header.spinning ? titleLabel.opacity : 0
        visible: opacity > 0
        running: visible
        Behavior on opacity { NumberAnimation { duration: 200; easing.type: Easing.InOutQuad } }
    }
    MacWhiteLabel {
        id: subtitleLabel
        variant: "sub"
        font.pixelSize: 14
        y: header.subtitleBaseline - baselineOffset
        width: Math.min(implicitWidth, header.width)
        elide: Text.ElideRight
        text: ""
        Component.onCompleted: { text = header.subtitle; header.shownKind = header.subtitleKind; }
        MouseArea {
            anchors.fill: parent
            anchors.margins: -4
            enabled: !header.searching
            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: header.modeChosen((header.mode + 1) % header.modes.length)
        }
    }
    // Crossfade when the subtitle changes meaning (another mode, entering or
    // leaving a search, results versus none, a count of marked items); new
    // numbers or query text of the same kind update in place.
    readonly property string subtitleKind: marked > 1 ? "marked"
        : searching ? (searchEmpty ? "none" : "results") : modes[mode % modes.length]
    property string shownKind: ""
    onSubtitleChanged: {
        if (subtitleKind !== shownKind) swap.restart();
        else if (!swap.running) subtitleLabel.text = subtitle;
    }
    SequentialAnimation {
        id: swap
        NumberAnimation { target: subtitleLabel; property: "opacity"; to: 0; duration: 80; easing.type: Easing.InQuad }
        ScriptAction { script: { header.shownKind = header.subtitleKind; subtitleLabel.text = header.subtitle; } }
        NumberAnimation { target: subtitleLabel; property: "opacity"; to: 1; duration: 140; easing.type: Easing.OutQuad }
        onFinished: subtitleLabel.text = header.subtitle
    }
}
