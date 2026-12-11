// One dock tile (docs/qml-dock-parity.md sections 2, 3, 6–13): the icon raster
// on the device grid, or the fallback letter; a folder's close arrow; the
// running dot; the window-count badge; a separator's line. The face nests as
// the page's does: the face box (magnified size) → enter/exit (transform,
// opacity, blur) → bounce or pin flash (press darkening) → the art.
import QtQuick
import QtQuick.Effects
import Quickshell
// Loads the native library that carries the shader resources.
import Surfboard.Stacks.Native
import "lib/counter-badge.mjs" as Badge
import "lib/vibrancy.mjs" as Vibrancy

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
    // The same for the face, which starts the ease at the size drawn before
    // the change (shell.qml faceFit); the box follows `fit`.
    property real faceFit: 1
    // Keyframe animations sampled this frame (Motion.pose): { enter, exit,
    // bounce, flash }, or null.
    property var pose: null
    property bool pressed: false
    // Before the startup reveal: invisible (`.dock:not(.startup-done)
    // .icon-enter`), the dot too; the springs cover it once they run.
    property bool held: false
    property bool startupDone: true
    // A bouncing tile's extra track below the edge while the dock hides
    // (parity 10a).
    property real track: 0
    // A folder pin whose stack is open shows the close arrow instead.
    property bool stackClose: false
    // Better Blur DX's backdrop probe (shell.qml): the dot and the separator
    // turn plus-darker over light backdrops (BackdropMark).
    property var probe: null
    property string arrowSource: ""
    // The exact rest raster holds while the icon has grown at most half a
    // device px (1 px to leave it), as the page's resting-raster hysteresis.
    property bool restingRaster: true
    // Magnifier parked: draw this zoom's exact device raster on the device grid
    // (the page refined held poses the same way), not the mipmapped one.
    property bool settled: false
    readonly property bool animated: pose !== null || pressed
    readonly property bool stareWanted: settled && !restingRaster && !animated && !stackClose && fit === 1
    // The drawn face's size (the rest raster's, zoomed), not the base's: where
    // the base is not a whole number of device px (an odd fitted size at 1.5),
    // the two differ by half a device px times the zoom, and the icons shrank
    // as the stare swapped in.
    readonly property int stareDevice: Math.round(faceDevice * zoom)
    onZoomChanged: {
        const growth = geometry.base * (zoom - 1) * dpr;
        restingRaster = growth <= (restingRaster ? 1 : 0.5);
    }
    readonly property bool separator: group.kind === "separator"
    // A separator whose dock menu is open lights up (SeparatorLine), easing
    // as the active dot's colour does.
    property bool lit: false
    property real litness: lit ? 1 : 0
    Behavior on litness { enabled: tile.startupDone; NumberAnimation { duration: 220; easing.type: Easing.Bezier; easing.bezierCurve: [0.25, 0.1, 0.25, 1, 1, 1] } }
    // An external drop's slot (no art; its mark while the drag is over).
    readonly property bool placeholder: Boolean(group.placeholder)
    property bool dropMark: false
    // Being dragged: the follower stands in for the face, line and dot.
    property bool dragging: false
    readonly property bool folder: group.kind === "folder"
    readonly property var windows: group.windows || []
    readonly property bool running: windows.length > 0
    readonly property bool active: windows.some(w => w.active)
    readonly property bool exiting: Boolean(group.exiting)
    readonly property real faceDevice: Math.round(geometry.base * dpr)
    readonly property real face: faceDevice / dpr
    // The face at full zoom, as the stare sizes it.
    readonly property int fullDevice: Math.round(faceDevice * (1 + geometry.zoomBump))
    readonly property string badgeLabel: {
        const label = Badge.counterBadgeLabel(windows.length, badgeSettings);
        return label === null ? "\u0000" : label;
    }

    // Live keyframe values. The startup spring plays on the enter layer too.
    readonly property var enterPose: pose ? (pose.exit || pose.enter || pose.startup || null) : null
    // A bounce outranks the flash (the page's selector specificity).
    readonly property var hopPose: pose ? (pose.bounce || pose.flash || null) : null
    readonly property bool bouncing: Boolean(pose && pose.bounce)
    // The raster is decoded (or there is none to wait for): the startup
    // reveal waits for every tile's, up to 90 ms.
    readonly property bool iconSettled: !group.icon || raster.painted || raster.status === Image.Error

    // The row's slide (shell.qml's Translate, visibility.offset): it moves
    // the tile in the window, not in the row's coordinates.
    property real slide: 0
    // The badge with its shadows in the window, on whole logical px, or null:
    // the icon glass's hole for it (docs/dock-icon-glass.md), so the glass
    // doesn't frost the shadows. Bound to every transform between the badge
    // and the row, so it is redone whenever one moves, before the frame's
    // polish sends the region with that frame; mapToItem applies them all.
    readonly property var badgeHole: {
        if (!badge.visible || !tile.parent) return null;
        void [tile.x, tile.y, tile.slide, tile.enterPose, tile.hopPose, pill.radius,
              faceFrame.x, faceFrame.y, faceFrame.width,
              enterScale.xScale, enterScale.yScale, enterTranslate.y,
              hopScale.xScale, hopScale.yScale, hopScale.origin, hopTranslate.y, trackTranslate.y,
              art.x, art.y, art.scale, badge.x, badge.y, badge.width, badge.height];
        const reach = Badge.badgeShadowReach();
        const mapped = badge.mapToItem(tile.parent, -reach, -reach, badge.width + 2 * reach, badge.height + 2 * reach);
        const scale = mapped.width / (badge.width + 2 * reach);
        return Badge.badgeHoleRect(Qt.rect(mapped.x, mapped.y + tile.slide, mapped.width, mapped.height),
                                   (pill.radius + reach) * scale);
    }
    // badgeHole as the region shell.qml cuts out of the icon glass.
    readonly property var badgeHoleRegion: holeRegion
    Region {
        id: holeRegion
        intersection: Intersection.Subtract
        x: tile.badgeHole ? tile.badgeHole.x : 0
        y: tile.badgeHole ? tile.badgeHole.y : 0
        width: tile.badgeHole ? tile.badgeHole.width : 0
        height: tile.badgeHole ? tile.badgeHole.height : 0
        radius: tile.badgeHole ? tile.badgeHole.radius : 0
    }

    width: boxWidth
    height: geometry.base * fit

    // A surface point (the parent's coordinates) on this tile: its BASE box or
    // its magnified face (the page's .icon box with its overflowing face).
    function hit(px, py) {
        if (placeholder || dragging || group.exiting) return false;
        const inBox = px >= x && px < x + width && py >= y && py < y + height;
        if (inBox || separator) return inBox;
        const fx = x + faceFrame.x, fy = y + faceFrame.y;
        return px >= fx && px < fx + faceFrame.width && py >= fy && py < fy + faceFrame.height;
    }

    // Separator: a 2 px line, 0.8 of BASE, centred in the box. It springs in
    // at startup with the icons, about its centre. Vibrant light, as bright as
    // the white at 0.22 it replaces over the reference plate (lib/vibrancy.mjs).
    SeparatorLine {
        id: line
        visible: tile.separator && !tile.dragging
        anchors.centerIn: parent
        height: tile.geometry.base * tile.fit * 0.8
        lit: tile.litness
        darkness: lineMark.darkness
        backdrop: lineMark.backdrop
        BackdropMark {
            id: lineMark
            probe: tile.separator ? tile.probe : null
        }
        opacity: tile.held ? 0 : tile.enterPose && tile.enterPose.opacity !== undefined ? tile.enterPose.opacity : 1
        transform: tile.enterPose ? [lineScale, lineTranslate] : []
        Scale {
            id: lineScale
            origin.x: line.width / 2
            origin.y: line.height / 2
            xScale: tile.enterPose ? tile.enterPose.transform.sx : 1
            yScale: tile.enterPose ? tile.enterPose.transform.sy : 1
        }
        Translate { id: lineTranslate; y: tile.enterPose ? tile.enterPose.transform.ty : 0 }
    }

    // The slot a drop opens: a faint rounded box while the drag is over it.
    Rectangle {
        visible: tile.placeholder && tile.dropMark
        anchors.fill: parent
        radius: 12
        color: Qt.rgba(1, 1, 1, 0.06)
        border.width: 2
        border.color: Qt.rgba(1, 1, 1, 0.1)
    }

    // The .icon-face box: the magnified size, on the box's bottom centre.
    Item {
        id: faceFrame
        visible: !tile.separator && !tile.placeholder
        opacity: tile.dragging ? 0 : 1
        width: tile.face * tile.zoom * tile.faceFit
        height: width
        x: (tile.width - width) / 2
        y: tile.height - height

        Item {
            id: enter
            anchors.fill: parent
            // Group opacity, over the layer below.
            opacity: tile.held ? 0 : tile.enterPose && tile.enterPose.opacity !== undefined ? tile.enterPose.opacity : 1
            // translate3d(0, y, 0) scale(sx, sy) about the face centre; none
            // at rest, so the scene keeps no transform node there.
            transform: tile.enterPose ? [enterScale, enterTranslate] : []
            Scale {
                id: enterScale
                origin.x: enter.width / 2
                origin.y: enter.height / 2
                xScale: tile.enterPose ? tile.enterPose.transform.sx : 1
                yScale: tile.enterPose ? tile.enterPose.transform.sy : 1
            }
            Translate { id: enterTranslate; y: tile.enterPose ? tile.enterPose.transform.ty : 0 }

            // blur() in the face's own coordinates, before the transform (CSS
            // applies filter, then transform), padded 3σ so it is not clipped.
            // A layer maps its texture onto its item's bounds, so the padding
            // is the item's own. Also while a pose without blur (the startup
            // spring) fades, for group opacity (the badge over the icon).
            Item {
                x: -30
                y: -30
                width: enter.width + 60
                height: enter.height + 60
                layer.enabled: tile.enterPose !== null && (tile.enterPose.blur !== undefined || enter.opacity < 1)
                layer.smooth: true
                layer.effect: DockBlur { blur: tile.enterPose && tile.enterPose.blur !== undefined ? tile.enterPose.blur : 0 }

                Item {
                    id: hop
                    x: 30
                    y: 30
                    width: enter.width
                    height: enter.height
                    readonly property var t: tile.hopPose ? tile.hopPose.transform : null
                    // The hidden track wraps the bounce (.launch-visibility-track).
                    readonly property bool tracked: tile.bouncing && tile.track > 0
                    transform: hop.t ? (hop.tracked ? [hopScale, hopTranslate, trackTranslate] : [hopScale, hopTranslate])
                        : hop.tracked ? [trackTranslate] : []
                    Translate { id: trackTranslate; y: tile.track }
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
                                scale: tile.zoom * tile.faceFit

                                Item {
                                    id: base
                                    anchors.fill: parent
                                    opacity: tile.stackClose ? 0 : 1
                                    Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.Bezier; easing.bezierCurve: [0, 0, 0.58, 1, 1, 1] } }

                                    // No icon: a letter tile, scaled with the zoom as
                                    // icon art is (the page grew its box and kept the
                                    // letter's size; the anchored letter stepped by
                                    // whole px as the box grew, and shook).
                                    Rectangle {
                                        anchors.fill: parent
                                        // Only without a usable icon, as the page's.
                                        visible: !tile.group.icon || raster.status === Image.Error
                                        radius: 12
                                        color: Qt.rgba(1, 1, 1, 0.14)
                                        // Explicit, not anchored: a centring anchor rounds
                                        // to whole px. Drawn as outlines, so the zoom's
                                        // scale keeps it sharp (as the badge's count);
                                        // unhinted, so the metrics match the outlines.
                                        Text {
                                            x: (parent.width - width) / 2
                                            y: (parent.height - height) / 2
                                            text: ((tile.group.name || "").trim()[0] || "?").toUpperCase()
                                            color: "white"
                                            font.family: tile.fontFamily
                                            font.pixelSize: 20
                                            font.weight: Font.DemiBold
                                            font.hintingPreference: Font.PreferNoHinting
                                            renderType: Text.CurveRendering
                                        }
                                    }
                                    IconImage {
                                        id: raster
                                        anchors.fill: parent
                                        visible: painted && (tile.restingRaster || !zoomed.painted)
                                        source: tile.group.icon || ""
                                        // The exact device raster, drawn 1:1 on the snapped face
                                        // (the page's rest raster). In device px: Qt multiplies
                                        // sourceSize by the devicePixelRatio only for scalable
                                        // formats (SVG/PDF), and these masters are PNG.
                                        sourceSize: Qt.size(tile.faceDevice, tile.faceDevice)
                                        fillMode: Image.PreserveAspectFit
                                    }
                                    // Magnified: the full-zoom device raster, mipmapped, so the
                                    // GPU samples it trilinearly at every intermediate size.
                                    IconImage {
                                        id: zoomed
                                        anchors.fill: parent
                                        visible: painted && !tile.restingRaster && !(tile.stareWanted && stare.status === Image.Ready)
                                        source: tile.group.icon || ""
                                        sourceSize: Qt.size(tile.fullDevice, tile.fullDevice)
                                        fillMode: Image.PreserveAspectFit
                                        mipmap: true
                                    }
                                }

                                // The stack's close arrow: always loaded, so opening the
                                // stack cross-fades at once (parity 9).
                                Item {
                                    anchors.fill: parent
                                    visible: tile.folder && opacity > 0
                                    opacity: tile.stackClose ? 1 : 0
                                    Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.Bezier; easing.bezierCurve: [0, 0, 0.58, 1, 1, 1] } }
                                    IconImage {
                                        id: arrowRest
                                        anchors.fill: parent
                                        visible: painted && (tile.restingRaster || !arrowZoomed.painted)
                                        source: tile.folder ? tile.arrowSource : ""
                                        sourceSize: Qt.size(tile.faceDevice, tile.faceDevice)
                                    }
                                    IconImage {
                                        id: arrowZoomed
                                        anchors.fill: parent
                                        visible: painted && !tile.restingRaster
                                        source: tile.folder ? tile.arrowSource : ""
                                        sourceSize: Qt.size(tile.fullDevice, tile.fullDevice)
                                        mipmap: true
                                    }
                                }

                                // Window-count badge: top/right −3 px from the face corner.
                                Item {
                                    id: badge
                                    visible: tile.windows.length > 1 && tile.badgeLabel !== "\u0000"
                                    readonly property real size: tile.badgeSettings.size || 24
                                    readonly property real fontSize: tile.badgeSettings.font_size || 13
                                    readonly property bool asterisk: tile.badgeLabel === "*"
                                    height: size
                                    // Symbols stay in a circle; only count text widens the pill.
                                    width: asterisk ? size : Math.max(size, label.implicitWidth + 2 * fontSize * 0.34)
                                    anchors.top: parent.top
                                    anchors.right: parent.right
                                    anchors.topMargin: -3
                                    anchors.rightMargin: -3

                                    // Badge.BADGE_SHADOWS, which the icon glass's hole
                                    // (badgeHole) is sized for.
                                    Repeater {
                                        model: Badge.BADGE_SHADOWS
                                        RectangularShadow {
                                            required property var modelData
                                            anchors.fill: pill
                                            radius: pill.radius
                                            offset.y: modelData.offsetY
                                            blur: modelData.blur
                                            color: Qt.rgba(0, 0, 0, modelData.alpha)
                                        }
                                    }
                                    Rectangle {
                                        id: pill
                                        anchors.fill: parent
                                        radius: height / 2
                                        color: tile.badgeSettings.background_color || "#BC3535"
                                        border.width: 1
                                        border.color: tile.badgeSettings.outline_color || "#BC3535"
                                    }
                                    // The count's ink, centred on the badge: the line box
                                    // the page centred (plus its hand-tuned lift) left the
                                    // digits off centre. Drawn as outlines, so the zoom's
                                    // scale keeps it sharp, as the asterisk's shapes are;
                                    // unhinted, so the metrics match the outlines.
                                    // Not on each count's own ink box: those come back
                                    // whole-pixel, so a round bottom (3, 5, 6, 8, 9) rounds a
                                    // pixel below the baseline and a flat one (2, 4, 7) does
                                    // not, and the flat digits sat 1-1.5 device px lower.
                                    // Across: the count's advance (tabular digits are drawn
                                    // centred in it). Up and down: one band for every digit.
                                    TextMetrics {
                                        id: ink
                                        font: label.font
                                        text: label.text
                                    }
                                    TextMetrics {
                                        id: digits
                                        font: label.font
                                        text: "0123456789"
                                    }
                                    Text {
                                        id: label
                                        visible: !badge.asterisk
                                        // Explicit, not anchored: a centring anchor rounds to
                                        // whole logical px (alignWhenCentered).
                                        x: (badge.width - ink.advanceWidth) / 2
                                        y: badge.height / 2 - baselineOffset - (digits.tightBoundingRect.y + digits.tightBoundingRect.height / 2)
                                        text: tile.badgeLabel === "\u0000" ? "" : tile.badgeLabel
                                        color: tile.badgeSettings.text_color || "#FFFFFF"
                                        font.family: tile.fontFamily
                                        font.pixelSize: badge.fontSize
                                        font.weight: Font.DemiBold
                                        font.features: { "tnum": 1 }
                                        font.hintingPreference: Font.PreferNoHinting
                                        renderType: Text.CurveRendering
                                    }
                                    // The page's asterisk SVG: a 24-unit box with three
                                    // 14-unit strokes, width 3, round caps, through its
                                    // centre. As rotated capsules it stays sharp under
                                    // the zoom's scale.
                                    Item {
                                        id: asteriskGlyph
                                        visible: badge.asterisk
                                        readonly property real unit: (tile.badgeSettings.asterisk_size || 12) / 24
                                        width: 24 * unit
                                        height: width
                                        x: (badge.width - width) / 2
                                        y: (badge.height - height) / 2
                                        Repeater {
                                            model: [0, 60, -60]
                                            Rectangle {
                                                required property real modelData
                                                width: 3 * asteriskGlyph.unit
                                                height: 17 * asteriskGlyph.unit
                                                radius: width / 2
                                                x: (asteriskGlyph.width - width) / 2
                                                y: (asteriskGlyph.height - height) / 2
                                                rotation: modelData
                                                color: label.color
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // The active dot's glow (the page's box-shadow 0 0 16px 4px): part of the
    // dot's ::after, so it paints above the face, under the dot itself.
    // Centred on the dot's unscaled box, as the box-shadow was. Blur 12, not
    // 16: the RectangularShadow this replaces (blur 16) measured as a
    // Gaussian of sigma 6, and that tighter glow is the accepted look.
    DockGlow {
        x: dot.x + dot.width / 2 - reach
        y: dot.y + dot.height / 2 - reach
        visible: dot.visible && tile.active && dotMark.darkness < 1
        opacity: dot.opacity * (1 - dotMark.darkness)
        dotRadius: dot.width / 2
        blur: 12
        spread: 4
    }

    // Running dot: bottom edge at bottomFill + indicator_offset above the screen
    // edge (the parent places the tile; this offset is from the BASE box bottom).
    // An exiting tile's dot leaves on its own, quicker curves. Vibrant light
    // (lib/vibrancy.mjs), as bright as the white it replaces over the
    // reference plate: solid for the active app, 0.45 for the others.
    Item {
        id: dot
        visible: !tile.separator && !tile.placeholder
        readonly property real size: tile.geometry.indicatorSize
        readonly property bool on: tile.running && !tile.exiting && !tile.dragging
        // Exiting and dragged tiles' dots leave on quicker curves.
        readonly property bool leaving: tile.exiting || tile.dragging
        width: size
        height: size
        x: (tile.width - size) / 2
        y: tile.height - tile.geometry.indicatorBottom - size
        property real lift: Vibrancy.vibrantLift(tile.active ? 1 : 0.45)
        // Over a light backdrop: the active dot solid black, the others
        // plus-darker (lib/vibrancy.mjs darkDotAlpha). Only the active switch
        // eases the alpha (as it does the lift); a new backdrop reading sets
        // it in one frame.
        property real activeness: tile.active ? 1 : 0
        readonly property real darkAlpha: activeness + (1 - activeness) * Vibrancy.darkDotAlpha(false, dotMark.backdrop)
        VibrantRect {
            rectWidth: dot.width
            rectHeight: dot.height
            cornerRadius: dot.width / 2
            lift: dot.lift
            darkness: dotMark.darkness
            darkAlpha: dot.darkAlpha
        }
        BackdropMark {
            id: dotMark
            probe: tile.separator || tile.placeholder ? null : tile.probe
        }
        // Opacity 0 before startup is done; scale and colour already set.
        opacity: on && tile.startupDone ? 1 : 0
        scale: on ? 1 : 0.35
        Behavior on opacity {
            NumberAnimation {
                duration: dot.leaving ? 160 : 180
                easing.type: Easing.Bezier
                easing.bezierCurve: dot.leaving ? [0, 0, 0.58, 1, 1, 1] : [0.25, 0.1, 0.25, 1, 1, 1]
            }
        }
        // No transitions before startup is done, but the fade in at done.
        Behavior on scale {
            enabled: tile.startupDone
            NumberAnimation {
                duration: dot.leaving ? 180 : 220
                easing.type: Easing.Bezier
                easing.bezierCurve: dot.leaving ? [0, 0, 0.58, 1, 1, 1] : [0.2, 0.9, 0.25, 1.35, 1, 1]
            }
        }
        Behavior on lift { enabled: tile.startupDone; NumberAnimation { duration: 220; easing.type: Easing.Bezier; easing.bezierCurve: [0.25, 0.1, 0.25, 1, 1, 1] } }
        Behavior on activeness { enabled: tile.startupDone; NumberAnimation { duration: 220; easing.type: Easing.Bezier; easing.bezierCurve: [0.25, 0.1, 0.25, 1, 1, 1] } }
    }
}
