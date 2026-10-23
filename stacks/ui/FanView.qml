import QtQuick
import "surfaces"
import "FanLayout.js" as Layout

Item {
    id: root
    required property var source
    property real progress: 0
    property bool nativeFade: false
    // Where "N More in …" opens the folder.
    property string fileManager: ""
    readonly property int iconSize: Layout.iconSize
    readonly property real bend: FanStyle.bend
    readonly property real originX: Layout.originX(width, bend)
    signal activated(string uri)
    signal menuRequested(var anchor, string uri, point position)
    signal dragRequested(string uri, string icon, string preview)
    readonly property bool overflow: source.matches > source.model.count
    readonly property int count: source.model.count + (overflow ? 1 : 0)

    // Horizontal span of the bottom row (pill and icon) at its final pose, in
    // this item's coordinates, or null before the selection arrives. Only this
    // row sits in the dock's tooltip band; higher rows clear it.
    function bottomRowExtent() {
        const pair = rows.count > 0 ? rows.itemAt(0) : null;
        if (!pair) return null;
        return [root.originX - root.iconSize / 2 - Layout.labelGap - pair.labelWidth,
            root.originX + root.iconSize / 2];
    }

    Repeater {
        id: rows
        model: root.visible ? root.count : 0
        delegate: Item {
            id: pair
            readonly property real labelWidth: label.width
            required property int index
            readonly property bool more: index === root.source.model.count
            readonly property var record: more ? null : root.source.model.get(index)
            readonly property real pose: Layout.pose(root.progress, index, root.count)
            readonly property bool hovered: labelPointer.containsMouse || fileIcon.hovered
                || moreLabel.containsMouse || moreIcon.containsMouse
            // Tilted rows resample anyway; the untilted row renders directly,
            // snapped to the device grid so its textures map 1:1 (1.5x scale
            // puts odd logical coordinates on half device pixels).
            readonly property bool tilted: Layout.angle(index, root.count, root.bend) > 0
            // The window's ratio, not the output's integer one (1.5, not 2).
            readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
            function snap(v) { return Math.round(v * dpr) / dpr; }
            x: snap(root.originX - width/2 + Layout.offset(index, root.count, root.bend) * pose)
            y: snap(root.height - Layout.bottomPadding - height - index * Layout.step * pose)
            width: root.iconSize; height: root.iconSize
            rotation: Layout.angle(index, root.count, root.bend) * pose
            // Preserve the stagger without applying the whole-window fade twice.
            opacity: root.nativeFade ? (root.progress > 0 ? pose/root.progress : 0) : pose
            scale: 0.8 + 0.2 * pose
            // Filename pills are the dock tooltip without its arrow.
            TooltipLabel {
                id: label
                anchors.right: parent.left
                anchors.rightMargin: Layout.labelGap
                anchors.verticalCenter: parent.verticalCenter
                text: pair.more ? qsTr("%1 More in %2").arg(root.source.matches-root.source.model.count)
                    .arg(root.fileManager || qsTr("File Manager")) : pair.record.name
                maximumWidth: Layout.maximumLabelWidth(root.width, root.bend)
                elide: pair.more ? Text.ElideRight : Text.ElideMiddle
                hovered: pair.hovered
                // Tilted rows resample one 2x texture with bilinear 2:1
                // sampling, which keeps the pill crisp (mipmaps blurred it);
                // the label pre-filters its glyphs in a nested layer.
                supersample: pair.tilted ? 2 : 1
                layer.enabled: pair.tilted
                layer.smooth: true
                layer.textureSize: Qt.size(Math.ceil(width * pair.dpr * 2), Math.ceil(height * pair.dpr * 2))
                FilePointer {
                    id: labelPointer
                    anchors.fill: parent
                    enabled: !pair.more
                    uri: pair.record ? pair.record.uri : ""
                    icon: pair.record ? pair.record.app_icon || pair.record.icon : "folder"
                    preview: pair.record ? pair.record.preview : ""
                    onActivated: uri => root.activated(uri)
                    onMenuRequested: (anchor, uri, position) => root.menuRequested(anchor, uri, position)
                    onDragRequested: (uri, icon, preview) => root.dragRequested(uri, icon, preview)
                }
                MouseArea {
                    id: moreLabel
                    anchors.fill: parent
                    enabled: pair.more
                    hoverEnabled: true
                    onClicked: root.activated(root.source.folderUri)
                }
            }
            TooltipBubble {
                anchors.fill: parent
                visible: pair.more
                radius: width / 2
                cornerRatio: 0.55228475 // a true circle; the tooltip's squircle handle would bulge it
                hovered: pair.hovered
                OpenFolderGlyph { anchors.centerIn: parent; width: 36; height: 36; color: TooltipStyle.textColor }
                MouseArea {
                    id: moreIcon
                    anchors.fill: parent
                    enabled: pair.more
                    hoverEnabled: true
                    onClicked: root.activated(root.source.folderUri)
                }
            }
            StackItem {
                id: fileIcon
                anchors.fill: parent
                visible: !pair.more
                hoverHighlight: false
                supersample: pair.tilted ? 2 : 1
                directory: pair.record ? !!pair.record.directory : false
                name: pair.record ? pair.record.name : ""
                uri: pair.record ? pair.record.uri : ""
                preview: pair.record ? pair.record.preview : ""
                mime: pair.record ? pair.record.mime : ""
                icon: pair.record ? pair.record.icon : "folder"
                appIcon: pair.record ? pair.record.app_icon || "" : ""
                missing: pair.record ? pair.record.app === "not-installed" : false
                onActivated: uri => root.activated(uri)
                onMenuRequested: (anchor, uri, position) => root.menuRequested(anchor, uri, position)
                onDragRequested: (uri, icon, preview) => root.dragRequested(uri, icon, preview)
            }
        }
    }
}
