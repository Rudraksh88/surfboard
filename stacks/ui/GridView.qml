import QtQuick
import "surfaces"

Item {
    id: root
    required property var source
    property real progress: 0
    property real contentOpacity: progress
    property real arrowX: width/2
    property int currentIndex: 0
    property int columns: 5
    property int cellWidth: 100
    property int cellHeight: 100
    signal activated(string uri)
    signal dismissed()
    signal filterChanged(string query)
    focus: true
    Keys.onPressed: event => {
        if (event.key === Qt.Key_Escape) {
            if (search.text) search.clear(); else root.dismissed();
        } else if (event.key === Qt.Key_Right) currentIndex++;
        else if (event.key === Qt.Key_Left) currentIndex--;
        else if (event.key === Qt.Key_Down) currentIndex += columns;
        else if (event.key === Qt.Key_Up) currentIndex -= columns;
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            if (source.model.count) root.activated(source.model.get(currentIndex).uri);
        } else if (event.text && !event.modifiers) {
            search.forceActiveFocus(); search.text += event.text;
        } else return;
        currentIndex = Math.max(0,Math.min(source.model.count-1,currentIndex));
        event.accepted = true;
    }
    GlassSurface {
        anchors.fill: parent
        arrowHeight: 8
        arrowX: root.arrowX
        radius: 18
        opacity: root.contentOpacity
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
                Keys.onDownPressed: root.forceActiveFocus()
                Text { text: "Filter files…"; color: "#aaffffff"; visible: !search.text }
            }
        }
    }
    Flickable {
        id: scroll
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
                    selected: cell.index === root.currentIndex
                    onFocused: root.currentIndex = cell.index
                    onActivated: uri => root.activated(uri)
                }
                Text {
                    x: 4; y: 74; width: parent.width-8
                    text: cell.name; color: "white"; font.pixelSize: 12
                    elide: Text.ElideMiddle; horizontalAlignment: Text.AlignHCenter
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
