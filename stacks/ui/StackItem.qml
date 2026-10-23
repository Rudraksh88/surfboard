import QtQuick
import QtQuick.Effects
import Quickshell
import Surfboard.Stacks.Native
import "surfaces"
import "surfaces/thumbnail"

Item {
    id: root
    property string name: ""
    property string uri: ""
    property string preview: ""
    property string icon: "application-x-generic"
    // A launcher's own icon (its desktop entry's Icon): a theme name or an
    // absolute path; empty for every other file.
    property string appIcon: ""
    // A launcher whose app is not installed (its TryExec program is missing):
    // its icon is dimmed, and a click explains instead of launching.
    property bool missing: false
    property string mime: ""
    readonly property bool video: mime.startsWith("video/")
    readonly property real filmstripRailWidth: 6
    property bool directory: false
    property bool selected: false
    property bool interactive: true
    property bool hoverHighlight: true
    // Photo frame and same-surface drop shadow, from Settings → Stacks
    // (ThumbnailStyle; the user-accepted square white frame and shadow by
    // default). The shadow also contributes to the compositor's alpha blur
    // mask; see docs/stacks-thumbnail-coverage.md for the accepted tradeoffs.
    property real frameRadius: ThumbnailStyle.cornerRadius
    property real frameWidth: ThumbnailStyle.frameWidth
    property color frameColor: ThumbnailStyle.frameColor
    property bool shadow: ThumbnailStyle.shadow
    // Previews are decoded near their largest on-screen size (2x layer of a
    // 62px item at 1.5x is 186px) and sampled bilinearly: trilinear mip
    // blending from the 256px cache file blurred them.
    property int previewDecodeSize: 192
    property int previewFadeMs: 220
    // Preserve the theme icon's supersampled layer. The preview mask/frame
    // uses its own coverage shader and shadow layer.
    property real supersample: 1
    // The window's ratio, not the output's integer one (1.5, not 2).
    readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
    readonly property bool hovered: pointer.containsMouse
    readonly property bool framed: !!preview && previewImage.status === Image.Ready
    // shared-mime-info icon for the file, falling back to the adapter's coarse name.
    readonly property string themeIcon: MimeIcons.themeIcon(root.uri, root.directory, root.icon)
    // A launcher's icon from the on-disk icon cache (AppIcons) once drawn;
    // until then a theme icon through the icon theme, a file as itself. A
    // missing icon reads as a program, as KDE shows one.
    readonly property string appIconSource: !appIcon ? ""
        : AppIcons.source(appIcon, IconKeeper.sourceSize.width)
            || (appIcon.startsWith("/") ? "" : Quickshell.iconPath(appIcon, true))
            || AppIcons.source("application-x-executable", IconKeeper.sourceSize.width)
            || Quickshell.iconPath("application-x-executable")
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
        layer.textureSize: Qt.size(Math.ceil(width * root.dpr * root.supersample),
            Math.ceil(height * root.dpr * root.supersample))
        Image {
            id: iconImage
            anchors.fill: parent
            source: root.appIconSource || Quickshell.iconPath(root.themeIcon, true) || Quickshell.iconPath(root.icon)
            sourceSize: IconKeeper.sourceSize
            asynchronous: true
            fillMode: IconKeeper.fillMode
            // Decoded once per helper, not per opening.
            onStatusChanged: if (status === Image.Ready) IconKeeper.keep(source)
            smooth: true
            mipmap: true
            antialiasing: true // feathered quad edges under the Fan tilt
            opacity: (1 - frame.opacity) * (root.missing ? 0.45 : 1)
            visible: opacity > 0
        }
    }
    Image {
        id: previewImage
        anchors.centerIn: parent
        width: root.video ? Math.max(1, root.width - root.filmstripRailWidth * 2) : root.width
        height: root.video ? Math.max(1, root.height - 2) : root.height
        source: root.preview
        sourceSize: Qt.size(root.previewDecodeSize, root.previewDecodeSize)
        asynchronous: true
        fillMode: Image.PreserveAspectFit
        smooth: true
        mipmap: false
        visible: false // sampled directly by ThumbnailSurface
    }
    // The framed preview crossfades in over the theme icon once decoded.
    Item {
        id: frame
        objectName: "stackThumbnailFrame"
        anchors.fill: parent
        opacity: root.framed ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: root.previewFadeMs; easing.type: Easing.OutQuad } }
        ThumbnailSurface {
            objectName: "stackThumbnailSurface"
            anchors.centerIn: parent
            source: previewImage
            bodySize: Qt.size(previewImage.paintedWidth + (root.video ? root.filmstripRailWidth * 2 : 0),
                previewImage.paintedHeight + (root.video ? 2 : 0))
            filmstrip: root.video
            railWidth: root.filmstripRailWidth
            cornerRadius: root.frameRadius
            frameColor: root.frameColor
            frameWidth: root.frameWidth
        }

        // Without the shadow there is no effect layer: the frame draws
        // directly (its coverage is evaluated at the target resolution).
        layer.enabled: root.shadow
        layer.effect: MultiEffect {
            shadowEnabled: true
            shadowBlur: 1.0
            blurMax: 32
            shadowColor: Qt.rgba(0, 0, 0, 0.5)
            shadowHorizontalOffset: 0
            shadowVerticalOffset: 4
            autoPaddingEnabled: true
        }
    }
    FilePointer {
        id: pointer
        anchors.fill: parent
        enabled: root.interactive
        uri: root.uri
        icon: root.appIcon || root.icon
        preview: root.preview
        onActivated: uri => root.activated(uri)
        onMenuRequested: (anchor, uri, position) => root.menuRequested(anchor, uri, position)
        onDragRequested: (uri, icon, preview) => root.dragRequested(uri, icon, preview)
        onEntered: root.focused()
    }
}
