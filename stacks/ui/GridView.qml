import QtQuick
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
    property int columns: 5
    property int cellWidth: 100
    property int cellHeight: 100
    signal activated(string uri)
    signal menuRequested(var anchor, string uri, point position)
    signal dragRequested(string uri, string icon, string preview)
    signal dismissed()
    signal filterChanged(string query)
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
        function onSelectionReady() { root.select(root.currentIndex < 0 ? 0 : root.currentIndex, true); }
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
    GlassSurface {
        anchors.fill: parent
        arrowHeight: 8
        arrowX: root.arrowX
        radius: 18
        opacity: root.contentOpacity
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
    }
    Column {
        x: 18; y: 15
        width: parent.width - 36
        spacing: 8
        opacity: root.contentOpacity
        Text {
            width: parent.width
            text: root.source.folder.split("/").filter(x => x.length).pop() || "/"
            color: "white"; font.pixelSize: 16; font.weight: 600
            elide: Text.ElideMiddle
        }
        Rectangle {
            width: parent.width; height: 30; radius: 7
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
    }
    Flickable {
        id: scroll
        objectName: "stackGridViewport"
        x: 12; y: 94; width: parent.width - 24; height: parent.height - y - 48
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
                width: root.cellWidth; height: root.cellHeight
                readonly property real targetX: (index % root.columns) * width
                readonly property real targetY: Math.floor(index / root.columns) * height
                x: targetX * root.progress + (root.arrowX-scroll.x-width/2) * (1-root.progress)
                y: targetY * root.progress + (scroll.height-height/2) * (1-root.progress)
                opacity: root.contentOpacity
                scale: 0.5 + 0.5 * root.progress
                StackItem {
                    x: (parent.width-width)/2; y: 6; width: 62; height: 62
                    name: cell.name; uri: cell.uri; preview: cell.preview; icon: cell.icon
                    mime: cell.mime
                    directory: cell.directory
                    selected: cell.index === root.currentIndex
                    interactive: false
                }
                Text {
                    x: 4; y: 74; width: parent.width-8
                    text: cell.name; color: "white"; font.pixelSize: 12
                    elide: Text.ElideMiddle; horizontalAlignment: Text.AlignHCenter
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
    Text {
        anchors.bottom: parent.bottom; anchors.bottomMargin: 20
        anchors.horizontalCenter: parent.horizontalCenter
        text: "Open in Dolphin  ↗"; color: "#ddffffff"; font.pixelSize: 13
        opacity: root.contentOpacity
        MouseArea { anchors.fill: parent; onClicked: root.activated(root.source.folderUri) }
    }
}
