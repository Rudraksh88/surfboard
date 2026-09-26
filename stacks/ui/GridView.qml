import QtQuick
import Surfboard.Stacks.Native
import "surfaces"

Item {
    id: root
    required property var source
    property real progress: 0
    property real contentOpacity: progress
    property real arrowX: width/2
    property bool filterPending: false
    property string currentId: ""
    readonly property int currentIndex: {
        for (let i = 0; i < source.model.count; i++)
            if (source.model.get(i).id === currentId) return i;
        return -1;
    }
    // Geometry measured from the user's mockup at 1.5 scale (logical px); see
    // docs/stacks-grid-revamp.md. The shell sizes the window from implicitWidth
    // and implicitHeight, and fixes `rows` per opening so filtering never
    // resizes the surface.
    readonly property int maxColumns: 6
    readonly property int cellWidth: 161
    readonly property int cellHeight: 218
    readonly property int sidePadding: 20
    readonly property int headerHeight: 90
    readonly property int bottomPadding: 12
    readonly property int maxBodyHeight: 703
    readonly property real arrowHeight: TooltipStyle.arrowHeight
    readonly property int columns: columnsFor(width)
    function columnsFor(panelWidth) {
        return Math.max(1, Math.min(maxColumns, Math.floor((panelWidth - sidePadding * 2) / cellWidth)));
    }
    property int rows: 1
    readonly property int thumbnailBox: 112
    readonly property int thumbnailSize: 100
    readonly property real dpr: Screen.devicePixelRatio
    // Cells land on the device grid so labels, frames and previews stay crisp
    // at fractional scales (161 px columns are 241.5 device px at 1.5).
    function snap(v) { return Math.round(v * dpr) / dpr; }
    implicitWidth: sidePadding * 2 + maxColumns * cellWidth
    implicitHeight: Math.min(maxBodyHeight, headerHeight + Math.max(1, rows) * cellHeight + bottomPadding)
        + arrowHeight
    signal activated(string uri)
    signal menuRequested(var anchor, string uri, point position)
    signal dragRequested(string uri, string icon, string preview)
    signal dismissed()
    signal filterChanged(string query)
    // The header's subtitle mode; the shell stores the user's choice.
    property alias subtitleMode: header.mode
    signal subtitleModeChosen(int mode)
    focus: true

    function resetSession() {
        search.clear();
        currentId = "";
        scroll.contentY = 0;
    }
    function select(index, reveal) {
        const count = source.model.count;
        if (!count) { currentId = ""; return; }
        index = Math.max(0, Math.min(count - 1, index));
        currentId = source.model.get(index).id;
        if (reveal) {
            const top = Math.floor(index / columns) * cellHeight;
            let y = scroll.contentY;
            if (top < y) y = top;
            else if (top + cellHeight > y + scroll.height) y = top + cellHeight - scroll.height;
            scroll.contentY = Math.max(0, Math.min(Math.max(0, scroll.contentHeight-scroll.height), y));
        }
    }
    function moveSelection(delta) {
        if (filterPending) return;
        select((currentIndex < 0 ? 0 : currentIndex) + delta, true);
    }
    function activateSelection() {
        if (!filterPending && currentIndex >= 0)
            activated(source.model.get(currentIndex).uri);
    }
    Connections {
        target: root.source
        // A fresh opening's first result sits at the top already; revealing it
        // here would measure the viewport before the window grows to Grid size.
        function onSelectionReady() {
            if (root.currentIndex >= 0) { root.select(root.currentIndex, true); return; }
            root.select(0, false);
            scroll.contentY = 0;
        }
    }
    Keys.onPressed: event => {
        if (event.key === Qt.Key_Escape) {
            if (search.text) search.clear(); else root.dismissed();
        } else if (event.key === Qt.Key_Right) moveSelection(1);
        else if (event.key === Qt.Key_Left) moveSelection(-1);
        else if (event.key === Qt.Key_Down) moveSelection(columns);
        else if (event.key === Qt.Key_Up) moveSelection(-columns);
        else if (event.key === Qt.Key_Home) moveSelection(-source.model.count);
        else if (event.key === Qt.Key_End) moveSelection(source.model.count);
        else if (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab) search.forceActiveFocus();
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            activateSelection();
        } else if (event.text && event.text.charCodeAt(0) >= 32
            && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))) {
            search.forceActiveFocus(); search.text += event.text;
        } else return;
        event.accepted = true;
    }
    PlatePanel {
        anchors.fill: parent
        arrowX: root.arrowX
        opacity: root.contentOpacity
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
    }
    GridHeader {
        id: header
        x: 30
        width: headerActions.x - x - 16
        height: root.headerHeight
        opacity: root.contentOpacity
        folder: root.source.folder
        query: search.text
        shown: root.source.model.count
        matches: root.source.matches
        directories: root.source.directories
        bytes: root.source.bytes
        ready: root.source.selected
        busy: root.filterPending || root.source.busy
        onModeChosen: mode => root.subtitleModeChosen(mode)
    }
    // Interim: the filter field and Open in Dolphin stay here until the header
    // pill replaces them.
    Row {
        id: headerActions
        anchors.right: parent.right; anchors.rightMargin: root.sidePadding + 4
        y: 22
        spacing: 12
        opacity: root.contentOpacity
        Rectangle {
            width: 240; height: 30; radius: 7
            color: "#18000000"; border.color: "#35ffffff"
            TextInput {
                id: search
                anchors.fill: parent; anchors.margins: 6
                color: "white"; font.pixelSize: 13
                selectByMouse: true
                onTextChanged: root.filterChanged(text)
                Keys.onEscapePressed: { if (text) clear(); else root.dismissed(); }
                Keys.onDownPressed: { root.forceActiveFocus(); root.moveSelection(0); }
                Keys.onTabPressed: { root.forceActiveFocus(); root.moveSelection(0); }
                Keys.onBacktabPressed: { root.forceActiveFocus(); root.moveSelection(0); }
                Keys.onReturnPressed: root.activateSelection()
                Keys.onEnterPressed: root.activateSelection()
                Text { text: "Filter files…"; color: "#aaffffff"; visible: !search.text }
            }
        }
        Text {
            id: openLink
            anchors.verticalCenter: parent.verticalCenter
            text: "Open in Dolphin  ↗"; color: "#ddffffff"; font.pixelSize: 13
            MouseArea { anchors.fill: parent; onClicked: root.activated(root.source.folderUri) }
        }
    }
    Flickable {
        id: scroll
        objectName: "stackGridViewport"
        x: root.sidePadding + Math.floor((parent.width - root.sidePadding * 2 - root.columns * root.cellWidth) / 2)
        y: root.headerHeight
        width: root.columns * root.cellWidth
        height: parent.height - y - root.bottomPadding - root.arrowHeight
        contentHeight: Math.ceil(root.source.model.count/root.columns) * root.cellHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Repeater {
            model: root.visible ? root.source.model : null
            delegate: Item {
                id: cell
                required property int index
                required property string name
                required property string uri
                required property string preview
                required property string icon
                required property string mime
                required property bool directory
                required property real size
                readonly property bool current: index === root.currentIndex
                width: root.cellWidth; height: root.cellHeight
                readonly property real targetX: root.snap((index % root.columns) * width)
                readonly property real targetY: root.snap(Math.floor(index / root.columns) * height)
                x: targetX * root.progress + (root.arrowX-scroll.x-width/2) * (1-root.progress)
                y: targetY * root.progress + (scroll.height-height/2) * (1-root.progress)
                opacity: root.contentOpacity
                scale: 0.5 + 0.5 * root.progress
                Item {
                    id: box
                    x: root.snap((cell.width - width) / 2)
                    width: root.thumbnailBox; height: root.thumbnailBox
                    VibrantRect {
                        rectWidth: box.width; rectHeight: box.height
                        cornerRadius: GridStyle.highlightRadius
                        lift: GridStyle.highlightLift
                        opacity: cell.current ? 1 : 0
                        visible: opacity > 0
                        Behavior on opacity {
                            NumberAnimation { duration: GridStyle.highlightFadeMs; easing.type: Easing.OutCubic }
                        }
                    }
                    // Fan's accepted photo frame and drop shadow (user, 2026-09-26).
                    StackItem {
                        x: (box.width - width) / 2; y: x
                        width: root.thumbnailSize; height: root.thumbnailSize
                        name: cell.name; uri: cell.uri; preview: cell.preview; icon: cell.icon
                        mime: cell.mime
                        directory: cell.directory
                        interactive: false
                        hoverHighlight: false
                        previewDecodeSize: Math.min(256, Math.ceil(width * root.dpr))
                    }
                }
                GridLabel {
                    y: box.height + 4
                    width: cell.width
                    name: cell.name
                    bytes: cell.directory ? -1 : cell.size
                    kind: MimeIcons.description(cell.uri, cell.directory)
                    selected: cell.current
                }
                FilePointer {
                    anchors.fill: parent
                    enabled: !root.filterPending
                    uri: cell.uri; icon: cell.icon; preview: cell.preview
                    onEntered: root.select(cell.index, false)
                    onActivated: uri => root.activated(uri)
                    onMenuRequested: (anchor, uri, position) => root.menuRequested(anchor, uri, position)
                    onDragRequested: (uri, icon, preview) => root.dragRequested(uri, icon, preview)
                }
            }
        }
    }
}
