import QtQuick
import "surfaces"

Item {
    id: root
    required property var source
    property real progress: 0
    property bool nativeFade: false
    property int iconSize: 64
    property real step: 78
    property real originX: width - 110
    signal activated(string uri)
    signal menuRequested(var anchor, string uri, point position)
    signal dragRequested(string uri, string icon, string preview)
    readonly property bool overflow: source.matches > source.model.count
    readonly property int count: source.model.count + (overflow ? 1 : 0)

    Repeater {
        model: root.visible ? root.count : 0
        delegate: Item {
            id: pair
            required property int index
            readonly property bool more: index === root.source.model.count
            readonly property var record: more ? null : root.source.model.get(index)
            readonly property real pose: Math.max(0, Math.min(1, (root.progress - index * 0.025) / (1 - index * 0.025)))
            x: root.originX - width/2 + Math.pow(index / Math.max(1, root.count-1), 2) * 50 * pose
            y: root.height - height - index * root.step * pose
            width: root.iconSize; height: root.iconSize
            rotation: index * 1.35 * pose
            // Preserve the stagger without applying the whole-window fade twice.
            opacity: root.nativeFade ? (root.progress > 0 ? pose/root.progress : 0) : pose
            scale: 0.65 + 0.35 * pose
            FileLabel {
                id: label
                anchors.right: parent.left
                anchors.rightMargin: 15
                anchors.verticalCenter: parent.verticalCenter
                text: pair.more ? (root.source.matches-root.source.model.count) + " more in Dolphin" : pair.record.name
                maximumWidth: Math.max(90, root.originX - root.iconSize/2 - 24)
                FilePointer {
                    anchors.fill: parent
                    enabled: !pair.more
                    uri: pair.record ? pair.record.uri : ""
                    icon: pair.record ? pair.record.icon : "folder"
                    preview: pair.record ? pair.record.preview : ""
                    onActivated: uri => root.activated(uri)
                    onMenuRequested: (anchor, uri, position) => root.menuRequested(anchor, uri, position)
                    onDragRequested: (uri, icon, preview) => root.dragRequested(uri, icon, preview)
                }
                MouseArea {
                    anchors.fill: parent
                    enabled: pair.more
                    onClicked: root.activated(root.source.folderUri)
                }
            }
            GlassSurface {
                anchors.fill: parent
                visible: pair.more
                radius: width / 2
                cornerRatio: 0.55228475
                Text { anchors.centerIn: parent; text: "↗"; color: "white"; font.pixelSize: 32 }
                MouseArea {
                    anchors.fill: parent
                    onClicked: root.activated(root.source.folderUri)
                }
            }
            StackItem {
                anchors.fill: parent
                visible: !pair.more
                name: pair.record ? pair.record.name : ""
                uri: pair.record ? pair.record.uri : ""
                preview: pair.record ? pair.record.preview : ""
                icon: pair.record ? pair.record.icon : "folder"
                onActivated: uri => root.activated(uri)
                onMenuRequested: (anchor, uri, position) => root.menuRequested(anchor, uri, position)
                onDragRequested: (uri, icon, preview) => root.dragRequested(uri, icon, preview)
            }
        }
    }
}
