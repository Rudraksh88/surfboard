// One dock tile at rest (docs/qml-dock-parity.md sections 3, 6, 7, 8): the
// icon raster on the device grid, or the fallback letter; the running dot; the
// window-count badge; a separator's line.
import QtQuick
import QtQuick.Effects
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
    // The exact rest raster holds while the icon has grown at most half a
    // device px (1 px to leave it), as the page's resting-raster hysteresis.
    property bool restingRaster: true
    // Magnifier parked: draw this zoom's exact device raster on the device grid
    // (the page refined held poses the same way), not the mipmapped one.
    property bool settled: false
    readonly property bool stareWanted: settled && !restingRaster
    readonly property int stareDevice: Math.round(geometry.base * zoom * dpr)
    onZoomChanged: {
        const growth = geometry.base * (zoom - 1) * dpr;
        restingRaster = growth <= (restingRaster ? 1 : 0.5);
    }
    readonly property bool separator: group.kind === "separator"
    readonly property var windows: group.windows || []
    readonly property bool running: windows.length > 0
    readonly property bool active: windows.some(w => w.active)
    readonly property real faceDevice: Math.round(geometry.base * dpr)
    readonly property real face: faceDevice / dpr
    readonly property string badgeLabel: {
        const label = Badge.counterBadgeLabel(windows.length, badgeSettings);
        return label === null ? "\u0000" : label;
    }

    width: boxWidth
    height: geometry.base

    // Separator: a 2 px line, 0.8 of BASE, centred in the box.
    Rectangle {
        visible: tile.separator
        anchors.centerIn: parent
        width: 2
        height: tile.geometry.base * 0.8
        radius: 2
        color: Qt.rgba(1, 1, 1, 0.22)
    }

    // Below the face (whose badge must stay on top), outside its scale so it
    // maps 1:1: left edge on the device grid
    // (in tile coordinates; the tile itself moves with the spread), bottom on
    // the face's bottom, which the rest snap already put on a device row.
    Image {
        id: stare
        visible: tile.stareWanted && status === Image.Ready
        source: tile.stareWanted ? (tile.group.icon || "") : ""
        sourceSize: Qt.size(tile.stareDevice, tile.stareDevice)
        width: tile.stareDevice / tile.dpr
        height: width
        x: Math.round((tile.x + tile.width / 2) * tile.dpr - tile.stareDevice / 2) / tile.dpr - tile.x
        y: tile.height - height
        fillMode: Image.PreserveAspectFit
        smooth: true
        asynchronous: true
    }

    Item {
        id: faceBox
        visible: !tile.separator
        width: tile.face
        height: tile.face
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        transformOrigin: Item.Bottom
        scale: tile.zoom

        Image {
            id: raster
            anchors.fill: parent
            visible: status === Image.Ready && (tile.restingRaster || zoomed.status !== Image.Ready)
            source: tile.group.icon || ""
            // The exact device raster, drawn 1:1 on the snapped face (the page's
            // rest raster). In device px: Qt multiplies sourceSize by the
            // devicePixelRatio only for scalable formats (SVG/PDF), and these
            // masters are PNG — a logical size loaded 58 px and stretched it.
            sourceSize: Qt.size(tile.faceDevice, tile.faceDevice)
            fillMode: Image.PreserveAspectFit
            smooth: true
            asynchronous: true
        }
        // Magnified: the full-zoom device raster, mipmapped, so the GPU samples
        // it trilinearly at every intermediate size (no shimmer from 4-tap
        // bilinear minification).
        Image {
            id: zoomed
            anchors.fill: parent
            visible: status === Image.Ready && !tile.restingRaster && !(tile.stareWanted && stare.status === Image.Ready)
            source: tile.group.icon || ""
            sourceSize: Qt.size(Math.round(tile.geometry.base * (1 + tile.geometry.zoomBump) * tile.dpr),
                                Math.round(tile.geometry.base * (1 + tile.geometry.zoomBump) * tile.dpr))
            fillMode: Image.PreserveAspectFit
            smooth: true
            mipmap: true
            asynchronous: true
        }

        Rectangle {
            id: fallback
            anchors.fill: parent
            visible: raster.status !== Image.Ready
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
    Rectangle {
        id: dot
        visible: !tile.separator
        readonly property real size: tile.geometry.indicatorSize
        width: size
        height: size
        radius: size / 2
        x: (tile.width - size) / 2
        y: tile.height - tile.geometry.indicatorBottom - size
        color: tile.active ? "white" : Qt.rgba(1, 1, 1, 0.45)
        opacity: tile.running ? 1 : 0
        scale: tile.running ? 1 : 0.35
        Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.Bezier; easing.bezierCurve: [0.25, 0.1, 0.25, 1, 1, 1] } }
        Behavior on scale { NumberAnimation { duration: 220; easing.type: Easing.Bezier; easing.bezierCurve: [0.2, 0.9, 0.25, 1.35, 1, 1] } }
        Behavior on color { ColorAnimation { duration: 220; easing.type: Easing.Bezier; easing.bezierCurve: [0.25, 0.1, 0.25, 1, 1, 1] } }
    }
}
