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
import QtQuick.Shapes
import org.kde.pipewire as PW
import QtQuick.Effects

Rectangle {
    id: panel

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
    // Shared with C++'s blur metadata publisher. This is exactly bubblePath's
    // outer-path clamp, so the compositor frost and painted pointer consume one
    // final centre rather than independently approximating it.
    readonly property real arrowDrawnCx: {
        const left = 1
        const right = Math.max(panel.width - 1, left)
        const arrow = panel.arrowMetrics(panel.width, panel.height, 1)
        const rawCx = arrowCx >= 0 ? arrowCx : panel.width / 2
        const low = left + arrow.radius + arrow.extent + 2
        const high = right - arrow.radius - arrow.extent - 2
        return low <= high ? Math.min(Math.max(rawCx, low), high) : (left + right) / 2
    }
    readonly property real arrowExtentHalf: {
        return panel.arrowMetrics(panel.width, panel.height, 1).extent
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
    radius: 10
    // The body + pointer are ONE continuous path (see bubblePath): fill and
    // both outlines follow the arrow exactly like the tooltip helper's cairo
    // path. The root Rectangle stays as the sized/animated container only.
    color: "transparent"
    border.width: 0

    // Port of the tooltip helper's append_tooltip_path (surfboard-tooltip.rs).
    // Tip and shoulder consume one shared flank budget, so every combination
    // remains monotonic; cx is clamped using that final joint extent.
    function bubblePath(w, h, inset) {
        const KAPPA = 0.5522847498
        const left = inset
        const top = inset
        const right = Math.max(w - inset, left)
        const polygonTipY = Math.max(h - inset, top)
        const bodyBottom = Math.max(h - Math.max(0, arrowHeight) - inset, top)
        const r = Math.max(0, Math.min(panel.radius, (right - left) / 2, (bodyBottom - top) / 2))
        const hd = r * KAPPA
        const arrow = panel.arrowMetrics(w, h, inset)
        const rawCx = arrowCx >= 0 ? arrowCx : w / 2
        const low = left + r + arrow.extent + 2
        const high = right - r - arrow.extent - 2
        const cx = low <= high ? Math.min(Math.max(rawCx, low), high) : (left + right) / 2

        let arrowPath = ""
        if (arrow.enabled) {
            const shoulderStartX = cx + arrow.extent
            const shoulderEndX = cx + arrow.half + arrow.ux * arrow.shoulder
            const shoulderEndY = bodyBottom + arrow.uy * arrow.shoulder
            const tipStartX = cx - arrow.ux * arrow.tip
            const tipStartY = polygonTipY - arrow.uy * arrow.tip
            const apexY = bodyBottom + arrow.apexHeight
            arrowPath = " L " + shoulderStartX + " " + bodyBottom
                + " C " + (cx + arrow.half + arrow.shoulder / 3) + " " + bodyBottom + " " + (cx + arrow.half + arrow.ux * arrow.shoulder / 3) + " " + (bodyBottom + arrow.uy * arrow.shoulder / 3) + " " + shoulderEndX + " " + shoulderEndY
                + " L " + tipStartX + " " + tipStartY
                + " C " + (tipStartX + arrow.ux * arrow.tipControl) + " " + (tipStartY + arrow.uy * arrow.tipControl) + " " + (cx + arrow.tipControl) + " " + apexY + " " + cx + " " + apexY
                + " C " + (cx - arrow.tipControl) + " " + apexY + " " + (2 * cx - (tipStartX + arrow.ux * arrow.tipControl)) + " " + (tipStartY + arrow.uy * arrow.tipControl) + " " + (2 * cx - tipStartX) + " " + tipStartY
                + " L " + (2 * cx - shoulderEndX) + " " + shoulderEndY
                + " C " + (cx - arrow.half - arrow.ux * arrow.shoulder / 3) + " " + (bodyBottom + arrow.uy * arrow.shoulder / 3) + " " + (cx - arrow.half - arrow.shoulder / 3) + " " + bodyBottom + " " + (2 * cx - shoulderStartX) + " " + bodyBottom
        }

        return "M " + (left + r) + " " + top
            + " L " + (right - r) + " " + top
            + " C " + (right - r + hd) + " " + top + " " + right + " " + (top + r - hd) + " " + right + " " + (top + r)
            + " L " + right + " " + (bodyBottom - r)
            + " C " + right + " " + (bodyBottom - r + hd) + " " + (right - r + hd) + " " + bodyBottom + " " + (right - r) + " " + bodyBottom
            + arrowPath
            + " L " + (left + r) + " " + bodyBottom
            + " C " + (left + r - hd) + " " + bodyBottom + " " + left + " " + (bodyBottom - r + hd) + " " + left + " " + (bodyBottom - r)
            + " L " + left + " " + (top + r)
            + " C " + left + " " + (top + r - hd) + " " + (left + r - hd) + " " + top + " " + (left + r) + " " + top
            + " Z"
    }

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        // fill + outer dark line at inset 1 (the old Rectangle border look) …
        ShapePath {
            strokeWidth: 1
            strokeColor: Qt.rgba(0, 0, 0, 0.5)
            fillColor: Qt.rgba(0, 0, 0, 0.5)
            PathSvg { path: panel.bubblePath(panel.width, panel.height, 1) }
        }
        // … and the subtle white inner line one step inside, like the tooltip.
        ShapePath {
            strokeWidth: 0.8
            strokeColor: Qt.rgba(1, 1, 1, 0.2)
            fillColor: "transparent"
            PathSvg { path: panel.bubblePath(panel.width, panel.height, 2) }
        }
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
