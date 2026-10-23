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
    // The pin's custom name; empty shows the folder's own.
    property string title: ""
    readonly property int currentIndex: {
        for (let i = 0; i < source.model.count; i++)
            if (source.model.get(i).id === currentId) return i;
        return -1;
    }
    // Geometry from the user's mockup at 1.5 scale (logical px), cells and
    // sides retuned live; see docs/stacks-grid-revamp.md. The shell sizes the
    // window from implicitWidth and implicitHeight, and fixes `rows` per
    // opening so filtering never resizes the surface.
    readonly property int maxColumns: 6
    readonly property int cellWidth: 166
    readonly property int cellHeight: 232
    readonly property int sidePadding: 22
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
    // The window's own device pixel ratio: on a fractional output (1.5)
    // Screen.devicePixelRatio is the output's rounded-up integer scale (2).
    readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
    // Cells land on the device grid so labels, frames and previews stay crisp
    // at fractional scales (166 px columns are 207.5 device px at 1.25).
    function snap(v) { return Math.round(v * dpr) / dpr; }
    // Previews decode at the output's scale, sent by the dock with each
    // opening, rather than at the window's own ratio: the stack's window is
    // rebuilt at every opening and starts at the integer scale (2) before the
    // fractional one arrives, so following it re-decoded every preview twice
    // per opening and showed its icon meanwhile. 0 (standalone) follows dpr.
    property real previewScale: 0
    readonly property real previewDpr: previewScale > 0 ? previewScale : dpr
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
        actions.reset();
        currentId = "";
        scroll.scrollTo(0);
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
            else if (top + cellHeight > y + scroll.bodyHeight) y = top + cellHeight - scroll.bodyHeight;
            scroll.scrollTo(Math.max(0, Math.min(scroll.bounds.hi, y)));
        }
    }
    function moveSelection(delta) {
        if (filterPending) return;
        // With nothing selected, keys start at the first item (End: the last).
        if (currentIndex < 0) select(delta >= source.model.count ? source.model.count - 1 : 0, true);
        else select(currentIndex + delta, true);
    }
    // A press on an item selects it and takes focus from the search field,
    // which then closes if empty; a press on empty space clears the selection
    // the same way. Hover only highlights.
    function pick(index) {
        forceActiveFocus();
        select(index, false);
    }
    function clearSelection() {
        forceActiveFocus();
        currentId = "";
    }
    function activateSelection() {
        if (!filterPending && currentIndex >= 0)
            activated(source.model.get(currentIndex).uri);
    }
    Connections {
        target: root.source
        // A retained selection is revealed. Otherwise a fresh opening selects
        // nothing (a click or the first arrow key picks) and search results
        // select their first match, so Enter in the field opens it; either way
        // the rows start at the top (revealing would measure the viewport
        // before the window grows to Grid size).
        function onSelectionReady() {
            root.emptySearch = !!root.source.query;
            if (root.currentIndex >= 0) { root.select(root.currentIndex, true); return; }
            if (actions.text) root.select(0, false);
            scroll.scrollTo(0);
        }
    }
    Keys.onPressed: event => {
        if (event.key === Qt.Key_Escape) {
            if (actions.text) actions.clearAndClose(); else root.dismissed();
        } else if (event.key === Qt.Key_Right) moveSelection(1);
        else if (event.key === Qt.Key_Left) moveSelection(-1);
        else if (event.key === Qt.Key_Down) moveSelection(columns);
        else if (event.key === Qt.Key_Up) moveSelection(-columns);
        else if (event.key === Qt.Key_Home) moveSelection(-source.model.count);
        else if (event.key === Qt.Key_End) moveSelection(source.model.count);
        else if (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab) actions.openSearch();
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            activateSelection();
        } else if (event.text && event.text.charCodeAt(0) >= 32
            && !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))) {
            actions.type(event.text);
        } else return;
        event.accepted = true;
    }
    PlatePanel {
        objectName: "stackGridPlate"
        anchors.fill: parent
        arrowX: root.arrowX
        opacity: root.contentOpacity
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onPressed: root.clearSelection() }
    }
    // Rows scroll under the header and down to the bottom edge (GridScroll):
    // the body spans the panel, on whole device pixels for its edge effect.
    GridScroll {
        id: scroll
        objectName: "stackGridViewport"
        x: root.snap(root.sidePadding + Math.floor((parent.width - root.sidePadding * 2 - root.columns * root.cellWidth) / 2))
        width: root.columns * root.cellWidth
        height: Math.floor((parent.height - root.arrowHeight) * root.dpr) / root.dpr
        headerHeight: root.headerHeight
        bottomPadding: root.bottomPadding
        rowsHeight: Math.ceil(root.source.model.count / root.columns) * root.cellHeight
        glassBackdrop: backdrop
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
                // A launcher's app ("application", "not-installed" or "link"),
                // kind line and icon.
                required property string app
                required property string app_kind
                required property string app_icon
                readonly property bool current: index === root.currentIndex
                readonly property bool hovered: cellPointer.containsMouse
                width: root.cellWidth; height: root.cellHeight
                readonly property real targetX: root.snap((index % root.columns) * width)
                readonly property real targetY: root.snap(Math.floor(index / root.columns) * height)
                // Opening and closing, cells gather at the pointer: at the
                // visible body's bottom edge, wherever it is scrolled.
                x: targetX * root.progress + (root.arrowX-scroll.x-width/2) * (1-root.progress)
                y: targetY * root.progress + (scroll.contentY+scroll.bodyHeight-height/2) * (1-root.progress)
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
                        opacity: cell.current ? GridStyle.selectedSquareOpacity
                            : cell.hovered ? GridStyle.selectedSquareOpacity * GridStyle.hoverOpacity : 0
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
                        appIcon: cell.app_icon
                        missing: cell.app === "not-installed"
                        mime: cell.mime
                        directory: cell.directory
                        interactive: false
                        hoverHighlight: false
                        previewDecodeSize: Math.min(256, Math.ceil(width * root.previewDpr))
                    }
                }
                GridLabel {
                    id: cellLabel
                    y: box.height + 4
                    width: cell.width
                    name: cell.name
                    // A launcher's file size says nothing about its app.
                    bytes: cell.directory || cell.app ? -1 : cell.size
                    // The adapter's label for launchers, which Sort by Kind ranks by.
                    kind: cell.app_kind || MimeIcons.description(cell.uri, cell.directory)
                    selected: cell.current
                    hovered: cell.hovered
                }
                FilePointer {
                    id: cellPointer
                    anchors.fill: parent
                    // The item is its thumbnail square and text rows; the
                    // rest of the cell is empty space. (Qt takes the mask only
                    // with this typed signature.)
                    containmentMask: QtObject {
                        function contains(point: point): bool {
                            return point.x >= box.x && point.x < box.x + box.width && point.y >= box.y
                                && point.y < box.y + box.height || cellLabel.hits(point.x - cellLabel.x, point.y - cellLabel.y);
                        }
                    }
                    enabled: !root.filterPending
                    uri: cell.uri; icon: cell.app_icon || cell.icon; preview: cell.preview
                    clickSelects: true
                    onSelectRequested: root.pick(cell.index)
                    onActivated: uri => root.activated(uri)
                    onMenuRequested: (anchor, uri, position) => root.menuRequested(anchor, uri, position)
                    onDragRequested: (uri, icon, preview) => root.dragRequested(uri, icon, preview)
                }
            }
        }
    }
    // The header pill's own blur, shown by the scroll edges while rows are
    // scrolled under the header.
    HeaderBackdrop {
        id: backdrop
        objectName: "stackGridBackdrop"
        source: scroll
        silhouette: actions.silhouette
        glass: Qt.rect(actions.x + actions.glassRect.x - scroll.x, actions.y + actions.glassRect.y - scroll.y,
                       actions.glassRect.width, actions.glassRect.height)
        extent: actions.silhouetteExtent
        active: scroll.contentY > 0
        topHeight: scroll.headerHeight + GridStyle.headerEdgeBelow
        strength: actions.opacity
    }
    // Whether the empty result on screen came from a search: its wording
    // follows the result, not the query still being typed.
    property bool emptySearch: false
    // An unavailable folder, an empty one or a search without matches:
    // centred in the whole Grid, header included (user), and gathering at the
    // pointer with the cells as the Grid opens and closes.
    GridMessage {
        id: message
        objectName: "stackGridMessage"
        readonly property bool unavailable: !!root.source.error
        readonly property real bodyBottom: scroll.y + root.headerHeight + scroll.bodyHeight
        visible: unavailable || root.source.model.count === 0
        warning: unavailable
        title: unavailable ? qsTr("Unavailable") : root.emptySearch ? qsTr("No matching files") : qsTr("This folder is empty")
        detail: unavailable ? root.source.error : ""
        x: root.snap((parent.width - width) / 2) * root.progress + (root.arrowX - width / 2) * (1 - root.progress)
        y: root.snap(scroll.y + (root.headerHeight + scroll.bodyHeight - height) / 2) * root.progress
            + (bodyBottom - height / 2) * (1 - root.progress)
        scale: 0.5 + 0.5 * root.progress
        opacity: root.contentOpacity
    }
    // Cells scrolled under the header are only glimpsed there: no hover or
    // clicks reach them (wheel events still scroll). The header's own empty
    // space is empty space too.
    MouseArea {
        width: parent.width; height: root.headerHeight
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onPressed: root.clearSelection()
    }
    GridHeader {
        id: header
        x: 30
        width: actions.x - x - 16
        height: root.headerHeight
        opacity: root.contentOpacity
        folder: root.source.folder
        customTitle: root.title
        query: actions.text
        shown: root.source.model.count
        matches: root.source.matches
        directories: root.source.directories
        bytes: root.source.bytes
        ready: root.source.selected
        busy: root.filterPending || root.source.busy
        onModeChosen: mode => root.subtitleModeChosen(mode)
    }
    // Open in file manager and Search, from 25 px in and 23 px down (mockup).
    HeaderActions {
        id: actions
        objectName: "stackGridActions"
        x: root.snap(parent.width - 25 - width)
        y: 23
        opacity: root.contentOpacity
        onOpenFolder: root.activated(root.source.folderUri)
        onTextEdited: text => root.filterChanged(text)
        onActivate: root.activateSelection()
        onLeave: { root.forceActiveFocus(); root.moveSelection(0); }
        onReturnFocus: root.forceActiveFocus()
        onDismissed: root.dismissed()
    }
}
