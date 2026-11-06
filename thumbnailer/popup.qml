// Thumbnail popup scene. Context properties from main.cpp:
//   windowModel  - WindowModel (uuid/title/appIcon/minimized/active/serial/node/failed)
//   host         - Host bridge: activate(uuid), closeWindow(uuid), hovered(bool)
//   maxRowWidth  - px cap for the tile row (tiles shrink uniformly beyond it)
//   thumbnailWidth/thumbnailHeight/thumbnailGap/thumbnailPadding - live geometry
// Thumbnails render into uniform configured tiles (PipeWireSourceItem
// letterboxes via its own aspect handling), so the popup never reflows when
// first frames or stream sizes arrive; the app icon placeholder crossfades out
// per tile.
//
// Size animation note (settled by eye, 2026-07-11): animating the window
// itself resizes the layer surface per frame — compositor-paced, not a full
// 120fps — but the compositor blur region then tracks the panel exactly. A
// transparent-envelope variant (GPU-smooth inner panel, two surface resizes)
// was tried and REJECTED: the blur rectangle lagged the animated panel, which
// reads worse than the slower-but-coherent whole-surface animation.

import QtQuick
import org.kde.pipewire as PW
import QtQuick.Effects
import Surfboard.Thumbnailer

Rectangle {
    id: panel

    // The popup's paint from the host (main.cpp `surfaceStyle`, src/main.rs
    // `popup_surface`): Settings → Window previews → Popup appearance, the
    // dock plate's glass while it matches, in the plate's keys, plus its own
    // corner radius and the tooltip's inset. Fallbacks mirror the plate's
    // defaults (stacks/ui/surfaces/PlateStyle.qml) and the popup's 10 px.
    readonly property var paint: surfaceStyle || ({})
    function paintValue(key, fallback) {
        const v = paint[key]
        return v === undefined || v === null ? fallback : v
    }
    function paintColor(key, fallback, alpha) {
        const c = Qt.color(paintValue(key, fallback))
        return Qt.rgba(c.r, c.g, c.b, alpha)
    }
    readonly property real inset: paintValue("inset", 1)
    // The context's pointer shape, named apart from the painter's own
    // properties of the same names.
    readonly property real pointerHeight: arrowHeight
    readonly property real pointerHalf: arrowHalf
    readonly property real pointerShoulder: arrowShoulder
    readonly property real pointerTipRadius: arrowTipRadius

    readonly property real baseTileW: thumbnailWidth
    readonly property real baseTileH: thumbnailHeight
    readonly property real tileGap: thumbnailGap
    readonly property real pad: thumbnailPadding
    readonly property real titleH: 20
    readonly property real titlePad: 14 // left/right inset on the title text
    readonly property int n: repeater.count
    readonly property real naturalRowW: n * baseTileW + Math.max(0, n - 1) * tileGap
    readonly property real shrink: Math.min(1, (maxRowWidth - 2 * pad) / Math.max(1, naturalRowW))
    readonly property real tileW: baseTileW * shrink
    readonly property real tileH: baseTileH * shrink

    // Once shown, the popup only ever grows, never shrinks: closing an end tile
    // would otherwise pull the surface out from under the pointer -> hover-exit
    // -> the grace timer dismisses it (seen live). The hold is a high-water mark
    // that is grown while hovered and never released (see panelHover), so there
    // is no shrink+recentre on the dismiss path — that resize was the source of
    // the left/right-edge dismiss ghost. Growth can't eject the pointer.
    readonly property real naturalW: row.width + 2 * pad
    property real holdW: 0
    onNaturalWChanged: if (panelHover.hovered && naturalW > holdW) holdW = naturalW

    // Fractional display scaling (this laptop runs at 1.5x): an odd logical
    // dimension maps to a half physical pixel, so the compositor drops the
    // bottom/right physical row and the edge outline clips. Snap the surface
    // to an even logical size — even * 1.5 always lands on the physical grid.
    // (SizeViewToRootObject copies these straight onto the layer surface; the
    // C++ side snaps the margins to match, see targetMargins in main.cpp.)
    function gridSnap(v) { return 2 * Math.ceil(v / 2) }
    // Grouped popup: drop the trailing " — AppName" that apps append after a
    // spaced dash / en-dash / em-dash / pipe / middle-dot. Only the LAST segment
    // goes, so "file - project - Visual Studio Code" keeps "file - project".
    // Never returns empty: titles that are just the app name, or have no such
    // separator, pass through unchanged.
    function titleOnly(t) {
        if (!t)
            return t
        var seps = [" — ", " – ", " - ", " | ", " · "]
        var cut = -1
        for (var i = 0; i < seps.length; ++i) {
            var idx = t.lastIndexOf(seps[i])
            if (idx > cut)
                cut = idx
        }
        if (cut > 0) {
            var head = t.substring(0, cut).trim()
            if (head.length > 0)
                return head
        }
        return t
    }
    // Final (un-animated) surface width. C++ anchors the layer margin to THIS,
    // not to the animating `width`, so the left edge holds still for the whole
    // resize (one wl commit per frame) instead of being re-centred every frame
    // -> no grow-right-then-slide-left wobble. See placeMargins in main.cpp.
    readonly property real targetW: gridSnap(Math.max(naturalW, holdW))
    // Tooltip-style pointer under the body (same drawn path + params as the
    // tooltip helper); the surface grows downward by the arrow height and the
    // tip x tracks the icon's live visual center (arrowCx from main.cpp, -1
    // until the first placement); the popup body itself remains rest-anchored.
    readonly property real arrowH: Math.ceil(Math.max(0, arrowHeight))
    readonly property real bodyBottomY: height - Math.max(0, arrowHeight)
    function arrowMetrics(w, h, inset) {
        const left = inset
        const top = inset
        const right = Math.max(w - inset, left)
        const tipY = Math.max(h - inset, top)
        const bodyBottom = Math.max(h - Math.max(0, arrowHeight) - inset, top)
        const r = Math.max(0, Math.min(panel.radius, (right - left) / 2, (bodyBottom - top) / 2))
        const ah = Math.max(0, Math.min(arrowHalf, (right - left) * 0.22))
        const rise = Math.max(0, tipY - bodyBottom)
        const flank = Math.hypot(ah, rise)
        if (rise <= 0 || flank <= 0)
            return { enabled: false, half: 0, shoulder: 0, tip: 0, tipControl: 0, apexHeight: 0, ux: 0, uy: 0, extent: 0, radius: r }

        const bodyRoom = Math.max(0, (right - left) / 2 - r - ah - 2)
        const requestedShoulder = Math.min(Math.max(0, arrowShoulder), bodyRoom)
        const requestedTip = Math.max(0, arrowTipRadius)
        const budget = flank * 0.98
        const shoulderReserve = Math.min(requestedShoulder, budget * 0.125)
        const tip = Math.min(requestedTip, Math.max(0, budget - shoulderReserve))
        const shoulder = Math.min(requestedShoulder, Math.max(0, budget - tip))
        const tipCircleRadius = tip * ah / rise
        const tipHalfArc = Math.atan2(rise, ah)
        const tipControl = 4 / 3 * tipCircleRadius * Math.tan(tipHalfArc / 4)
        const apexHeight = Math.max(0, rise - (flank - ah) / rise * tip)
        return {
            enabled: true,
            half: ah,
            shoulder: shoulder,
            tip: tip,
            tipControl: tipControl,
            apexHeight: apexHeight,
            ux: -ah / flank,
            uy: rise / flank,
            extent: ah + shoulder,
            radius: r
        }
    }
    // Shared with C++'s blur metadata publisher. This is exactly the painter's
    // pointer clamp (tooltippaint.cpp `ArrowCurve::centerX`, the same radius
    // and inset), so the compositor frost and painted pointer consume one
    // final centre rather than independently approximating it.
    readonly property real arrowDrawnCx: {
        const left = panel.inset
        const right = Math.max(panel.width - panel.inset, left)
        const arrow = panel.arrowMetrics(panel.width, panel.height, panel.inset)
        const rawCx = arrowCx >= 0 ? arrowCx : panel.width / 2
        const low = left + arrow.radius + arrow.extent + 2
        const high = right - arrow.radius - arrow.extent - 2
        return low <= high ? Math.min(Math.max(rawCx, low), high) : (left + right) / 2
    }
    readonly property real arrowExtentHalf: {
        return panel.arrowMetrics(panel.width, panel.height, panel.inset).extent
    }
    width: targetW
    height: gridSnap(row.height + 2 * pad) + arrowH
    // Animate width only AFTER the popup has opened. On first open the width
    // binding settles from its initial value to the full row width; animating
    // that — with the left-anchored constant margin — makes a wide popup slide
    // in from the right. Snap the open, animate later add/remove growth.
    property bool wReady: false
    Timer { interval: 150; running: true; onTriggered: panel.wReady = true }
    Behavior on width {
        enabled: panel.wReady
        NumberAnimation { duration: 180; easing.type: Easing.OutCubic }
    }
    radius: paintValue("radius", 10)
    // The root Rectangle stays as the sized/animated container only; the
    // surface below paints body and pointer as one path.
    color: "transparent"
    border.width: 0

    // The Grid panel's surface (stacks/ui/surfaces/PlatePanel.qml): the dock
    // tooltip's cairo painter and arrow equations, fed the plate's (or the
    // popup's own) fill, outline and glass, with the plate's rules where they
    // differ from the tooltip's and the glass light carried into the pointer.
    TooltipSurface {
        anchors.fill: parent
        continuousArrowLight: true
        plateRules: true
        radius: panel.radius
        cornerRatio: panel.paintValue("k", 0.8)
        arrowHeight: panel.pointerHeight
        arrowHalfWidth: panel.pointerHalf
        arrowShoulder: panel.pointerShoulder
        arrowTipRadius: panel.pointerTipRadius
        inset: panel.inset
        // The painter clamps the pointer exactly as arrowDrawnCx does.
        arrowX: arrowCx >= 0 ? arrowCx : NaN
        fillColor: panel.paintColor("background_color", "#000000", panel.paintValue("background_opacity", 0.3))
        outlineStyle: panel.paintValue("outline_style", "dual")
        outerOutlineColor: panel.paintColor("outer_outline_color", "#121212", 1)
        innerOutlineColor: panel.paintColor("inner_outline_color", "#FFFFFF", 1)
        glassDeepDepth: panel.paintValue("glass_deep_depth", 25.6)
        glassDeepLight: panel.paintValue("glass_deep_light", 0.06556862745098039)
        glassRimDepth: panel.paintValue("glass_rim_depth", 2.4)
        glassRimLight: panel.paintValue("glass_rim_light", 0.38149019607843135)
        glassOuterWidth: panel.paintValue("glass_outer_width", 1)
        glassOuterOpacity: panel.paintValue("glass_outer_opacity", 0.5)
        glassOuterPlusDarker: panel.paintValue("glass_outer_plus_darker", true)
        glassOuterCenterStrength: panel.paintValue("glass_outer_center_strength", 0.45)
        glassOuterCornerReach: panel.paintValue("glass_outer_corner_reach", 0.3)
    }

    HoverHandler {
        id: panelHover
        onHoveredChanged: {
            // Grow the hold on enter; NEVER release it on exit. Releasing (holdW
            // = 0) let the surface shrink+recentre on pointer-leave, which — with
            // the centred constant-margin anchor — moves BOTH side edges inward at
            // once. If a dismiss follows (grace timer), KWin clears the blur from
            // those vacated edges a frame late: the left/right-edge dismiss ghost.
            // Holding the width means zero resize on the dismiss path.
            if (hovered)
                panel.holdW = Math.max(panel.holdW, panel.naturalW)
            host.hovered(hovered)
        }
    }

    Row {
        id: row
        anchors.horizontalCenter: parent.horizontalCenter
        y: panel.pad
        spacing: panel.tileGap

        Repeater {
            id: repeater
            model: windowModel

            delegate: Column {
                id: tile
                spacing: 8

                required property string uuid
                required property string title
                required property string appIcon
                required property bool minimized
                required property bool active
                required property var serial
                required property int node
                required property bool failed

                // hover/click cover the WHOLE tile (thumbnail + title)
                HoverHandler { id: tileHover }

                TapHandler {
                    acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                    onTapped: (eventPoint, button) => {
                        // stacked TapHandlers BOTH fire on one release (Qt
                        // passive grabs): a ✕ click must not also activate
                        if (closeHover.hovered)
                            return;
                        if (button === Qt.MiddleButton)
                            host.closeWindow(tile.uuid);
                        else
                            host.activate(tile.uuid);
                    }
                }

                Rectangle {
                    id: thumbBox
                    width: panel.tileW
                    height: panel.tileH
                    radius: 4
                    clip: true
                    color: Qt.rgba(1, 1, 1, 0.08)
                    border.width: 0
                    // opacity: tile.minimized ? 0.55 : 1.0
                    opacity: 1

                    PW.PipeWireSourceItem {
                        id: pwSource
                        anchors.fill: parent
                        anchors.margins: 1
                        visible: (tile.serial > 0 || tile.node > 0) && !tile.failed
                        // v6 serial is stable across aggressive PipeWire node-id
                        // reuse. Never let the later `created(node)` event replace
                        // an already-bound serial stream; nodeId is pre-v6 fallback.
                        objectSerial: tile.serial > 0 ? tile.serial : 0
                        nodeId: tile.serial > 0 ? 0 : (tile.node > 0 ? tile.node : 0)
                        opacity: ready ? 1 : 0
                        Behavior on opacity { NumberAnimation { duration: 160 } }
                    }

                    // app icon placeholder: shown until frames flow
                    // (forever, if the stream failed)
                    Image {
                        anchors.centerIn: parent
                        width: Math.min(64, panel.tileH * 0.45)
                        height: width
                        sourceSize: Qt.size(width, height)
                        // dock tiles ship data: URIs; bare names resolve via
                        // the theme provider (handy for handcrafted specs)
                        source: !tile.appIcon ? ""
                              : tile.appIcon.startsWith("data:") || tile.appIcon.startsWith("file:")
                                  ? tile.appIcon
                              : tile.appIcon.startsWith("/") ? "file://" + tile.appIcon
                              : "image://theme/" + tile.appIcon
                        visible: !pwSource.ready || tile.failed
                        opacity: visible ? 0.8 : 0
                        Behavior on opacity { NumberAnimation { duration: 160 } }
                    }

                    // A Rectangle paints its own border before its children, so
                    // PipeWireSourceItem would cover the hover/active stroke. Draw
                    // the stroke as a final overlay instead.
                    Rectangle {
                        anchors.fill: parent
                        color: "transparent"
                        radius: thumbBox.radius
                        border.width: tileHover.hovered || tile.active ? 2 : 1
                        border.color: tileHover.hovered ? Qt.rgba(1, 1, 1, 0.32)
                                    : tile.active       ? Qt.rgba(1, 1, 1, 0.22)
                                                        : Qt.rgba(1, 1, 1, 0)
                        z: 2
                    }

                    // close button, revealed on tile hover (Windows style)
                    Rectangle {
                        anchors.top: parent.top
                        anchors.right: parent.right
                        anchors.margins: 5
                        width: 20
                        height: 20
                        radius: 10
                        color: closeHover.hovered ? Qt.rgba(1, 1, 1, 0.5)
                                                  : Qt.rgba(1, 1, 1, 0.2)
                        visible: tileHover.hovered || closeHover.hovered
                        z: 3

                        Text {
                            anchors.centerIn: parent
                            text: "✕"
                            color: "white"
                            font.pixelSize: 11
                        }
                        HoverHandler { id: closeHover }
                        TapHandler {
                            onTapped: host.closeWindow(tile.uuid)
                        }
                    }
                }

                Text {
                    id: titleText
                    width: panel.tileW
                    height: panel.titleH
                    leftPadding: panel.titlePad
                    rightPadding: panel.titlePad
                    text: panel.titleOnly(tile.title)
                    color: "white"
                    opacity: 0.35
                    font: Qt.font({
                        family: "Inter Variable",
                        weight: 600,
                        letterSpacing: -0.3,
                        features: { "cpsp": 1, "ss04": 1, "cv03": 1, "cv04": 1 },
                        variableAxes: { "wght": 600, "opsz": 19 },
                        hintingPreference: Font.PreferNoHinting,
                        pixelSize: 14
                    })

                    layer.enabled: true
                    layer.smooth: true
                    layer.textureSize: Qt.size(Math.ceil(width * 2), Math.ceil(height * 2))
                    layer.effect: MultiEffect {
                        brightness: 0.88
                        contrast: 0.1
                        saturation: 1.0
                    }
                    elide: Text.ElideMiddle
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
    }
}
