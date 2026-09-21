import QtQuick
import QtQuick.Effects
import Quickshell
import Surfboard.Stacks.Native

Item {
    id: root
    property string name: ""
    property string uri: ""
    property string preview: ""
    property string icon: "application-x-generic"
    property bool directory: false
    property bool selected: false
    property bool interactive: true
    property bool hoverHighlight: true
    // Preview frame: a white 30% hairline with subtle rounded corners. The
    // stack surface is compositor-blurred as a whole, so the hairline shows
    // the blurred backdrop. No soft shadow: it would enter the alpha-blurred
    // buffer (see stacks-plan.md, blur and shadows).
    property real frameRadius: 5
    property color frameColor: Qt.rgba(1, 1, 1, 0.3)
    // >1 renders the icon/preview/frame into a mipmapped layer at that multiple
    // of the device pixel ratio, so hairlines and edges resample smoothly when
    // the item is tilted (Fan). Unrotated views keep the direct path.
    property real supersample: 1
    readonly property bool hovered: pointer.containsMouse
    readonly property bool framed: !!preview && image.status === Image.Ready
    // shared-mime-info icon for the file, falling back to the adapter's coarse name.
    readonly property string themeIcon: MimeIcons.themeIcon(root.uri, root.directory, root.icon)
    signal activated(string uri)
    signal menuRequested(var anchor, string uri, point position)
    signal dragRequested(string uri, string icon, string preview)
    signal focused()
    Rectangle {
        anchors.fill: parent
        anchors.margins: -4
        color: root.selected || (root.hoverHighlight && pointer.containsMouse) ? "#25ffffff" : "transparent"
        border.color: root.selected ? "#88ffffff" : "transparent"
        radius: 8
        antialiasing: true
    }
    Item {
        id: visual
        anchors.fill: parent
        layer.enabled: root.supersample > 1
        layer.smooth: true
        layer.mipmap: true
        layer.textureSize: Qt.size(Math.ceil(width * Screen.devicePixelRatio * root.supersample),
            Math.ceil(height * Screen.devicePixelRatio * root.supersample))
        Image {
            id: image
            anchors.fill: parent
            source: root.preview || Quickshell.iconPath(root.themeIcon, true) || Quickshell.iconPath(root.icon)
            sourceSize: Qt.size(256, 256)
            asynchronous: true
            fillMode: Image.PreserveAspectFit
            smooth: true
            mipmap: true
            antialiasing: true // feathered quad edges under the Fan tilt
            visible: !root.framed
        }
        // Rounded mask over the painted preview rect, inset one pixel so the
        // image edge sits inside the hairline and resamples smoothly when tilted.
        Item {
            id: maskShape
            anchors.fill: parent
            visible: false
            Rectangle {
                anchors.centerIn: parent
                width: Math.max(0, image.paintedWidth - 2)
                height: Math.max(0, image.paintedHeight - 2)
                radius: root.frameRadius
                color: "white"
                antialiasing: true
            }
        }
        ShaderEffectSource {
            id: mask
            sourceItem: maskShape
            hideSource: true
            smooth: true
            visible: false
        }
        MultiEffect {
            anchors.fill: parent
            visible: root.framed
            source: image
            maskEnabled: true
            maskSource: mask
        }
        Rectangle {
            anchors.centerIn: parent
            visible: root.framed
            width: image.paintedWidth
            height: image.paintedHeight
            radius: root.frameRadius + 1
            color: "transparent"
            border.color: root.frameColor
            border.width: 1
            antialiasing: true
        }
    }
    FilePointer {
        id: pointer
        anchors.fill: parent
        enabled: root.interactive
        uri: root.uri
        icon: root.icon
        preview: root.preview
        onActivated: uri => root.activated(uri)
        onMenuRequested: (anchor, uri, position) => root.menuRequested(anchor, uri, position)
        onDragRequested: (uri, icon, preview) => root.dragRequested(uri, icon, preview)
        onEntered: root.focused()
    }
}
