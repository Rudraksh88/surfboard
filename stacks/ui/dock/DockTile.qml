// One dock tile (docs/qml-dock-parity.md sections 2, 3, 6–13): the icon raster
// on the device grid, or the fallback letter; a folder's close arrow; the
// running dot; the window-count badge; a separator's line. The face nests as
// the page's does: the face box (magnified size) → enter/exit (transform,
// opacity, blur) → bounce or pin flash (press darkening) → the art.
import QtQuick
import QtQuick.Effects
// Loads the native library that carries the shader resources.
import Surfboard.Stacks.Native
import "lib/counter-badge.mjs" as Badge

Item {
    id: tile
    required property var group
    required property var geometry
    required property var badgeSettings
    required property real dpr
    property string fontFamily: Qt.application.font.family
    // Logical size of the BASE box; the face is snapped to whole device px.
    property real boxWidth: geometry.base
    // Magnified scale (1 at rest), about the face's bottom centre.
    property real zoom: 1
    // Drawn size over the fitted size, below 1 or above while an auto-fit
    // change eases (the rasters stay at the fitted size).
    property real fit: 1
    // Keyframe animations sampled this frame (Motion.pose): { enter, exit,
    // bounce, flash }, or null.
    property var pose: null
    property bool pressed: false
    // A folder pin whose stack is open shows the close arrow instead.
    property bool stackClose: false
    property string arrowSource: ""
    // The exact rest raster holds while the icon has grown at most half a
    // device px (1 px to leave it), as the page's resting-raster hysteresis.
    property bool restingRaster: true
    // Magnifier parked: draw this zoom's exact device raster on the device grid
    // (the page refined held poses the same way), not the mipmapped one.
    property bool settled: false
    readonly property bool animated: pose !== null || pressed
    readonly property bool stareWanted: settled && !restingRaster && !animated && !stackClose && fit === 1
    readonly property int stareDevice: Math.round(geometry.base * zoom * dpr)
    onZoomChanged: {
        const growth = geometry.base * (zoom - 1) * dpr;
        restingRaster = growth <= (restingRaster ? 1 : 0.5);
    }
    readonly property bool separator: group.kind === "separator"
    readonly property bool folder: group.kind === "folder"
    readonly property var windows: group.windows || []
    readonly property bool running: windows.length > 0
    readonly property bool active: windows.some(w => w.active)
    readonly property bool exiting: Boolean(group.exiting)
    readonly property real faceDevice: Math.round(geometry.base * dpr)
    readonly property real face: faceDevice / dpr
    readonly property int fullDevice: Math.round(geometry.base * (1 + geometry.zoomBump) * dpr)
    readonly property string badgeLabel: {
        const label = Badge.counterBadgeLabel(windows.length, badgeSettings);
        return label === null ? "\u0000" : label;
    }

    // Live keyframe values.
    readonly property var enterPose: pose ? (pose.exit || pose.enter || null) : null
    // A bounce outranks the flash (the page's selector specificity).
    readonly property var hopPose: pose ? (pose.bounce || pose.flash || null) : null
    readonly property bool bouncing: Boolean(pose && pose.bounce)

    width: boxWidth
    height: geometry.base * fit

    // A surface point (the parent's coordinates) on this tile: its BASE box or
    // its magnified face (the page's .icon box with its overflowing face).
    function hit(px, py) {
        const inBox = px >= x && px < x + width && py >= y && py < y + height;
        if (inBox || separator) return inBox;
        const fx = x + faceFrame.x, fy = y + faceFrame.y;
        return px >= fx && px < fx + faceFrame.width && py >= fy && py < fy + faceFrame.height;
    }

    // Separator: a 2 px line, 0.8 of BASE, centred in the box.
    Rectangle {
        visible: tile.separator
        anchors.centerIn: parent
        width: 2
        height: tile.geometry.base * tile.fit * 0.8
        radius: 2
        color: Qt.rgba(1, 1, 1, 0.22)
    }

    // The .icon-face box: the magnified size, on the box's bottom centre.
    Item {
        id: faceFrame
        visible: !tile.separator
        width: tile.face * tile.zoom * tile.fit
        height: width
        x: (tile.width - width) / 2
        y: tile.height - height

        Item {
            id: enter
            anchors.fill: parent
            readonly property real s: tile.enterPose ? tile.enterPose.transform.sx : 1
            // Group opacity, over the blurred layer below.
            opacity: tile.enterPose && tile.enterPose.opacity !== undefined ? tile.enterPose.opacity : 1
            // translate3d(0, y, 0) scale(s) about the face centre; none at
            // rest, so the scene keeps no transform node there.
            transform: tile.enterPose ? [enterScale, enterTranslate] : []
            Scale { id: enterScale; origin.x: enter.width / 2; origin.y: enter.height / 2; xScale: enter.s; yScale: enter.s }
            Translate { id: enterTranslate; y: tile.enterPose ? tile.enterPose.transform.ty : 0 }

            // blur() in the face's own coordinates, before the transform (CSS
            // applies filter, then transform), padded 3σ so it is not clipped.
            // A layer maps its texture onto its item's bounds, so the padding
            // is the item's own.
            Item {
                x: -30
                y: -30
                width: enter.width + 60
                height: enter.height + 60
                layer.enabled: tile.enterPose !== null
                layer.smooth: true
                layer.effect: DockBlur { blur: tile.enterPose && tile.enterPose.blur !== undefined ? tile.enterPose.blur : 0 }

                Item {
                    id: hop
                    x: 30
                    y: 30
                    width: enter.width
                    height: enter.height
                    readonly property var t: tile.hopPose ? tile.hopPose.transform : null
                    transform: hop.t ? [hopScale, hopTranslate] : []
                    // Bounces scale about the bottom centre, the flash about
                    // the face centre.
                    Scale {
                        id: hopScale
                        origin.x: hop.width / 2
                        origin.y: tile.bouncing ? hop.height : hop.height / 2
                        xScale: hop.t ? hop.t.sx : 1
                        yScale: hop.t ? hop.t.sy : 1
                    }
                    Translate { id: hopTranslate; y: hop.t ? hop.t.ty : 0 }

                    // brightness(0.72) on everything but the dot, instantly;
                    // padded for the badge's corner and shadow.
                    Item {
                        x: -8
                        y: -8
                        width: hop.width + 16
                        height: hop.height + 16
                        layer.enabled: tile.pressed
                        layer.effect: ShaderEffect {
                            property var source
                            readonly property real brightness: 0.72
                            fragmentShader: "qrc:/surfboard/stacks/dockdim.frag.qsb"
                        }

                        Item {
                            id: face
                            x: 8
                            y: 8
                            width: hop.width
                            height: hop.height

                            // No icon: a letter; its box grows with the face, its text not.
                            Rectangle {
                                anchors.fill: parent
                                visible: raster.status !== Image.Ready
                                opacity: tile.stackClose ? 0 : 1
                                Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.Bezier; easing.bezierCurve: [0, 0, 0.58, 1, 1, 1] } }
                                radius: 12
                                color: Qt.rgba(1, 1, 1, 0.14)
                                Text {
                                    anchors.centerIn: parent
                                    text: ((tile.group.name || "").trim()[0] || "?").toUpperCase()
                                    color: "white"
                                    font.family: tile.fontFamily
                                    font.pixelSize: 20
                                    font.weight: Font.DemiBold
                                    renderType: Text.NativeRendering
                                }
                            }

                            // Outside the art's scale so it maps 1:1: left edge on the device
                            // grid, bottom on the face's (already a device row).
                            Image {
                                id: stare
                                visible: tile.stareWanted && status === Image.Ready
                                source: tile.stareWanted ? (tile.group.icon || "") : ""
                                sourceSize: Qt.size(tile.stareDevice, tile.stareDevice)
                                width: tile.stareDevice / tile.dpr
                                height: width
                                x: Math.round((tile.x + tile.width / 2) * tile.dpr - tile.stareDevice / 2) / tile.dpr - tile.x - faceFrame.x
                                y: face.height - height
                                fillMode: Image.PreserveAspectFit
                                smooth: true
                                asynchronous: true
                            }

                            // The art at BASE, scaled with the zoom about its bottom centre.
                            Item {
                                id: art
                                width: tile.face
                                height: tile.face
                                // Explicit, not anchored: a centring anchor
                                // rounds to whole px (alignWhenCentered).
                                x: (face.width - width) / 2
                                y: face.height - height
                                transformOrigin: Item.Bottom
                                scale: tile.zoom * tile.fit

                                Item {
                                    id: base
                                    anchors.fill: parent
                                    opacity: tile.stackClose ? 0 : 1
                                    Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.Bezier; easing.bezierCurve: [0, 0, 0.58, 1, 1, 1] } }

                                    Image {
                                        id: raster
                                        anchors.fill: parent
                                        visible: status === Image.Ready && (tile.restingRaster || zoomed.status !== Image.Ready)
                                        source: tile.group.icon || ""
                                        // The exact device raster, drawn 1:1 on the snapped face
                                        // (the page's rest raster). In device px: Qt multiplies
                                        // sourceSize by the devicePixelRatio only for scalable
                                        // formats (SVG/PDF), and these masters are PNG.
                                        sourceSize: Qt.size(tile.faceDevice, tile.faceDevice)
                                        fillMode: Image.PreserveAspectFit
                                        smooth: true
                                        asynchronous: true
                                        retainWhileLoading: true
                                    }
                                    // Magnified: the full-zoom device raster, mipmapped, so the
                                    // GPU samples it trilinearly at every intermediate size.
                                    Image {
                                        id: zoomed
                                        anchors.fill: parent
                                        visible: status === Image.Ready && !tile.restingRaster && !(tile.stareWanted && stare.status === Image.Ready)
                                        source: tile.group.icon || ""
                                        sourceSize: Qt.size(tile.fullDevice, tile.fullDevice)
                                        fillMode: Image.PreserveAspectFit
                                        smooth: true
                                        mipmap: true
                                        asynchronous: true
                                        retainWhileLoading: true
                                    }
                                }

                                // The stack's close arrow: always loaded, so opening the
                                // stack cross-fades at once (parity 9).
                                Item {
                                    anchors.fill: parent
                                    visible: tile.folder && opacity > 0
                                    opacity: tile.stackClose ? 1 : 0
                                    Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.Bezier; easing.bezierCurve: [0, 0, 0.58, 1, 1, 1] } }
                                    Image {
                                        id: arrowRest
                                        anchors.fill: parent
                                        visible: status === Image.Ready && (tile.restingRaster || arrowZoomed.status !== Image.Ready)
                                        source: tile.folder ? tile.arrowSource : ""
                                        sourceSize: Qt.size(tile.faceDevice, tile.faceDevice)
                                        smooth: true
                                        asynchronous: true
                                        retainWhileLoading: true
                                    }
                                    Image {
                                        id: arrowZoomed
                                        anchors.fill: parent
                                        visible: status === Image.Ready && !tile.restingRaster
                                        source: tile.folder ? tile.arrowSource : ""
                                        sourceSize: Qt.size(tile.fullDevice, tile.fullDevice)
                                        smooth: true
                                        mipmap: true
                                        asynchronous: true
                                        retainWhileLoading: true
                                    }
                                }

                                // Window-count badge: top/right −3 px from the face corner.
                                Item {
                                    id: badge
                                    visible: tile.windows.length > 1 && tile.badgeLabel !== "\u0000"
                                    readonly property real size: tile.badgeSettings.size || 22
                                    readonly property real fontSize: tile.badgeSettings.font_size || 12
                                    height: size
                                    width: Math.max(size, label.implicitWidth + 2 * fontSize * 0.34)
                                    anchors.top: parent.top
                                    anchors.right: parent.right
                                    anchors.topMargin: -3
                                    anchors.rightMargin: -3

                                    RectangularShadow {
                                        anchors.fill: pill
                                        radius: pill.radius
                                        offset.y: 1
                                        blur: 3
                                        color: Qt.rgba(0, 0, 0, 0.45)
                                    }
                                    RectangularShadow {
                                        anchors.fill: pill
                                        radius: pill.radius
                                        blur: 1
                                        color: Qt.rgba(0, 0, 0, 0.35)
                                    }
                                    Rectangle {
                                        id: pill
                                        anchors.fill: parent
                                        radius: height / 2
                                        color: tile.badgeSettings.background_color || "#000000"
                                        border.width: 1
                                        border.color: tile.badgeSettings.outline_color || "#585858"
                                    }
                                    Text {
                                        id: label
                                        anchors.centerIn: parent
                                        anchors.verticalCenterOffset: -0.5
                                        text: tile.badgeLabel === "\u0000" ? "" : tile.badgeLabel
                                        color: tile.badgeSettings.text_color || "#ECECEC"
                                        font.family: tile.fontFamily
                                        font.pixelSize: badge.fontSize
                                        font.weight: Font.DemiBold
                                        font.features: { "tnum": 1 }
                                        renderType: Text.NativeRendering
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // The active dot's glow (CSS box-shadow 0 0 16px 4px): part of the dot's
    // ::after, so it paints above the face, under the dot itself.
    RectangularShadow {
        anchors.fill: dot
        visible: dot.visible && tile.active
        opacity: dot.opacity
        radius: dot.radius
        blur: 16
        spread: 4
        color: Qt.rgba(1, 1, 1, 0.6)
    }

    // Running dot: bottom edge at bottomFill + indicator_offset above the screen
    // edge (the parent places the tile; this offset is from the BASE box bottom).
    // An exiting tile's dot leaves on its own, quicker curves.
    Rectangle {
        id: dot
        visible: !tile.separator
        readonly property real size: tile.geometry.indicatorSize
        readonly property bool on: tile.running && !tile.exiting
        width: size
        height: size
        radius: size / 2
        x: (tile.width - size) / 2
        y: tile.height - tile.geometry.indicatorBottom - size
        color: tile.active ? "white" : Qt.rgba(1, 1, 1, 0.45)
        opacity: on ? 1 : 0
        scale: on ? 1 : 0.35
        Behavior on opacity {
            NumberAnimation {
                duration: tile.exiting ? 160 : 180
                easing.type: Easing.Bezier
                easing.bezierCurve: tile.exiting ? [0, 0, 0.58, 1, 1, 1] : [0.25, 0.1, 0.25, 1, 1, 1]
            }
        }
        Behavior on scale {
            NumberAnimation {
                duration: tile.exiting ? 180 : 220
                easing.type: Easing.Bezier
                easing.bezierCurve: tile.exiting ? [0, 0, 0.58, 1, 1, 1] : [0.2, 0.9, 0.25, 1.35, 1, 1]
            }
        }
        Behavior on color { ColorAnimation { duration: 220; easing.type: Easing.Bezier; easing.bezierCurve: [0.25, 0.1, 0.25, 1, 1, 1] } }
    }
}
