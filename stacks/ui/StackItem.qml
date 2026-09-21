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
    property real frameWidth: 2
    property color frameColor: Qt.rgba(1, 1, 1, 0.3)
    // Previews are decoded near their largest on-screen size (2x layer of a
    // 62px item at 1.5x is 186px) and sampled bilinearly: trilinear mip
    // blending from the 256px cache file blurred them.
    property int previewDecodeSize: 192
    property int previewFadeMs: 220
    // >1 renders the icon/preview/frame into a mipmapped layer at that multiple
    // of the device pixel ratio, so hairlines and edges resample smoothly when
    // the item is tilted (Fan). Unrotated views keep the direct path.
    property real supersample: 1
    readonly property bool hovered: pointer.containsMouse
    readonly property bool framed: !!preview && previewImage.status === Image.Ready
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
            id: iconImage
            anchors.fill: parent
            source: Quickshell.iconPath(root.themeIcon, true) || Quickshell.iconPath(root.icon)
            sourceSize: Qt.size(256, 256)
            asynchronous: true
            fillMode: Image.PreserveAspectFit
            smooth: true
            mipmap: true
            antialiasing: true // feathered quad edges under the Fan tilt
            opacity: 1 - frame.opacity
            visible: opacity > 0
        }
        Image {
            id: previewImage
            anchors.fill: parent
            source: root.preview
            sourceSize: Qt.size(root.previewDecodeSize, root.previewDecodeSize)
            asynchronous: true
            fillMode: Image.PreserveAspectFit
            smooth: true
            mipmap: false
            visible: false // drawn through the mask below
        }
        // The framed preview crossfades in over the theme icon once decoded.
        Item {
            id: frame
            anchors.fill: parent
            opacity: root.framed ? 1 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: root.previewFadeMs; easing.type: Easing.OutQuad } }
            // Rounded mask over the painted preview rect, inset by the hairline
            // so the image edge sits inside it and resamples smoothly when tilted.
            Item {
                id: maskShape
                anchors.fill: parent
                visible: false
                Rectangle {
                    anchors.centerIn: parent
                    width: Math.max(0, previewImage.paintedWidth - root.frameWidth * 2)
                    height: Math.max(0, previewImage.paintedHeight - root.frameWidth * 2)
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
                source: previewImage
                maskEnabled: true
                maskSource: mask
            }
            Rectangle {
                anchors.centerIn: parent
                width: previewImage.paintedWidth
                height: previewImage.paintedHeight
                radius: root.frameRadius + root.frameWidth
                color: "transparent"
                border.color: root.frameColor
                border.width: root.frameWidth
                antialiasing: true
            }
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
