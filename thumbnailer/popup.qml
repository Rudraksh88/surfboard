// Thumbnail popup scene. Context properties from main.cpp:
//   windowModel  - WindowModel (uuid/title/appIcon/minimized/active/maximized/
//                  closeable/minimizable/maximizable/serial/node/failed)
//   host         - Host bridge: activate(uuid), closeWindow(uuid),
//                  toggleMinimized(uuid), toggleMaximized(uuid), hovered(bool)
//   maxRowWidth  - px cap for the popup (tiles shrink uniformly beyond it, down
//                  to the window buttons' pill); screenWidth - the hard limit
//   thumbnailWidth/thumbnailHeight/thumbnailGap/thumbnailPadding - live geometry
// Thumbnails render into uniform configured tiles on the device grid, each
// capture fitted and centred here (not by PipeWireSourceItem) and cut to the
// tile's concentric squircle, so the popup never reflows when first frames or
// stream sizes arrive; the app icon placeholder crossfades out per tile.
//
// Size animation note (settled by eye, 2026-07-11): animating the window
// itself resizes the layer surface per frame — compositor-paced, not a full
// 120fps — but the compositor blur region then tracks the panel exactly. A
// transparent-envelope variant (GPU-smooth inner panel, two surface resizes)
// was tried and REJECTED: the blur rectangle lagged the animated panel, which
// reads worse than the slower-but-coherent whole-surface animation.

import QtQuick
import org.kde.pipewire as PW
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

    // Tiles sit on whole device pixels (1.5 here: a 333 px tile is 499.5 px),
    // so their frames and captures land crisp and centred; see snap().
    readonly property real dpr: Window.window ? Window.window.devicePixelRatio : 1
    function snap(v) { return Math.round(v * dpr) / dpr }
    function snapDown(v) { return Math.floor(v * dpr + 1e-6) / dpr }

    readonly property real baseTileW: thumbnailWidth
    readonly property real baseTileH: thumbnailHeight
    readonly property real tileGap: snap(thumbnailGap)
    readonly property real pad: thumbnailPadding
    // The title row is the window buttons' height, so they sit as far inside
    // the popup's top edge as the tiles sit inside its sides: the padding on
    // both axes (with a corner radius of padding - inset + 8, the user's 19
    // at 12, the close disc is concentric with the popup's corner). The
    // title's text box is taller and centred on the row.
    readonly property real buttonSize: 16
    readonly property real buttonGap: 6
    // The window buttons' pill: the three discs, and the title erased
    // `pillReach` past either end of them (shaders/title.frag).
    readonly property real pillReach: 8
    readonly property real pillW: 3 * buttonSize + 2 * buttonGap + 2 * pillReach
    readonly property real titleH: buttonSize
    readonly property real titleTextH: 20
    readonly property real titlePad: 14 // left/right inset on the title text
    // Title row above the capture (false: below it), kept in release 114.
    readonly property bool titleOnTop: true
    readonly property real titleGap: snap(12)
    // The title's vibrancy (MultiEffect's contrast and brightness on white,
    // shaders/title.frag): its light is `vibrancyGain` times its alpha, and
    // the window buttons' discs carry the same light (shaders/button.frag).
    readonly property real titleContrast: 0.1
    readonly property real titleBrightness: 0.88
    readonly property real vibrancyGain: 1 + 0.5 * titleContrast + titleBrightness
    readonly property int n: repeater.count
    // Many windows: tiles shrink uniformly so the popup keeps within
    // maxRowWidth (the gaps keep their size), but never narrower than the
    // buttons' pill, so the buttons never overhang the capture. Past that the
    // popup outgrows the cap, up to the screen less the host's 4 px margins;
    // only a row too long even for the screen takes tiles below the pill.
    function fitTileW(popupW) {
        return (popupW - 2 * pad - Math.max(0, n - 1) * tileGap) / Math.max(1, n)
    }
    readonly property real tileScale: Math.min(1,
        Math.max(fitTileW(maxRowWidth), pillW) / baseTileW,
        fitTileW(screenWidth - 8) / baseTileW)
    readonly property real tileW: snapDown(baseTileW * tileScale)
    readonly property real tileH: snapDown(baseTileH * tileScale)
    // Concentric corners: a tile's corner is the popup's, shrunk by how far
    // the tile sits inside the popup's painted edge (its padding, less the
    // painter's inset), and the same squircle (exponent matched to the
    // popup's cubic K, as its pointed blur mask is). 4 px at least, the
    // radius tiles had before, so small popups keep soft corners.
    readonly property real tileRadius: Math.max(4, radius - (pad - inset))
    readonly property real cornerExponent: -Math.LN2 / Math.log(0.5 + 0.375 * paintValue("k", 0.8))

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
        // As the Grid's PlatePanel: bell light, side rim, dithered glow.
        bellRim: true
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

    // A QuickLook-style window button: a disc of the title's vibrant light
    // with its glyph cut out (shaders/button.frag). Inert, and fainter, where
    // the window does not allow it.
    component WindowButton: Item {
        id: button
        // close, minimize, maximize, restore or unminimize
        property string kind: "close"
        property bool allowed: true
        readonly property bool hovered: buttonHover.hovered
        signal activated()
        width: panel.buttonSize
        height: panel.buttonSize
        ShaderEffect {
            // a unit proud of the disc (its 16-unit box), for its antialiased edge
            anchors.fill: parent
            anchors.margins: -button.width / 16
            property real glyph: ["close", "minimize", "maximize", "restore", "unminimize"].indexOf(button.kind)
            property real level: !button.allowed ? 0.12 : buttonHover.hovered ? 0.45 : 0.3
            property real gain: panel.vibrancyGain
            Behavior on level { NumberAnimation { duration: 120 } }
            fragmentShader: "qrc:/shaders/button.frag.qsb"
        }
        HoverHandler { id: buttonHover }
        TapHandler {
            enabled: button.allowed
            onTapped: button.activated()
        }
    }

    Row {
        id: row
        // On the device grid, like the tiles, so every frame lands crisp.
        x: panel.snap((panel.width - width) / 2)
        y: panel.pad
        spacing: panel.tileGap

        Repeater {
            id: repeater
            model: windowModel

            delegate: Item {
                id: tile
                width: panel.tileW
                height: panel.tileH + panel.titleGap + panel.titleH

                required property string uuid
                required property string title
                required property string appIcon
                required property bool minimized
                required property bool active
                required property var serial
                required property int node
                required property bool failed
                required property bool maximized
                required property bool closeable
                required property bool minimizable
                required property bool maximizable

                // hover/click cover the WHOLE tile (thumbnail + title)
                HoverHandler { id: tileHover }

                TapHandler {
                    acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                    onTapped: (eventPoint, button) => {
                        // stacked TapHandlers BOTH fire on one release (Qt
                        // passive grabs): a window button's click must not
                        // also activate
                        if (buttons.hovered)
                            return;
                        if (button === Qt.MiddleButton)
                            host.closeWindow(tile.uuid);
                        else
                            host.activate(tile.uuid);
                    }
                }

                Item {
                    id: frame
                    y: panel.titleOnTop ? panel.titleH + panel.titleGap : 0
                    width: panel.tileW
                    height: panel.tileH
                    // The hover / active ring's width, drawn just outside the
                    // frame so it never lies over the capture.
                    readonly property real ringWidth: 2

                    ShaderEffect {
                        x: -frame.ringWidth
                        y: -frame.ringWidth
                        width: frame.width + 2 * frame.ringWidth
                        height: frame.height + 2 * frame.ringWidth
                        property size size: Qt.size(width * panel.dpr, height * panel.dpr)
                        property real inset: frame.ringWidth * panel.dpr
                        property real radius: panel.tileRadius * panel.dpr
                        property real exponent: panel.cornerExponent
                        property real ringWidth: frame.ringWidth * panel.dpr
                        property color fill: Qt.rgba(1, 1, 1, 0.08)
                        property color ring: tileHover.hovered ? Qt.rgba(1, 1, 1, 0.32)
                                           : tile.active       ? Qt.rgba(1, 1, 1, 0.22)
                                                               : Qt.rgba(1, 1, 1, 0)
                        Behavior on ring { ColorAnimation { duration: 120 } }
                        fragmentShader: "qrc:/shaders/frame.frag.qsb"
                    }

                    // The capture, letterboxed here rather than by
                    // PipeWireSourceItem: KPipeWire fits and centres the stream in
                    // whole logical pixels (QRect::moveCenter), up to one logical
                    // pixel off-centre. Its item keeps the stream's own size, so
                    // it paints its full bounds, and a scale maps it onto this
                    // rect, centred on the device grid; the rect is then cut to
                    // the tile's squircle (shaders/squircle.frag).
                    Item {
                        id: capture
                        readonly property size stream: pwSource.streamSize
                        readonly property bool sized: stream.width > 0 && stream.height > 0
                        readonly property real fit: sized
                            ? Math.min(frame.width / stream.width, frame.height / stream.height) : 0
                        width: panel.snap(stream.width * fit)
                        height: panel.snap(stream.height * fit)
                        x: panel.snap((frame.width - width) / 2)
                        y: panel.snap((frame.height - height) / 2)
                        opacity: pwSource.ready ? 1 : 0
                        Behavior on opacity { NumberAnimation { duration: 160 } }
                        layer.enabled: sized && pwSource.visible
                        layer.effect: ShaderEffect {
                            property size size: Qt.size(capture.width * panel.dpr, capture.height * panel.dpr)
                            property real radius: panel.tileRadius * panel.dpr
                            property real exponent: panel.cornerExponent
                            fragmentShader: "qrc:/shaders/squircle.frag.qsb"
                        }

                        PW.PipeWireSourceItem {
                            id: pwSource
                            width: capture.stream.width
                            height: capture.stream.height
                            transform: Scale {
                                xScale: capture.sized ? capture.width / capture.stream.width : 0
                                yScale: capture.sized ? capture.height / capture.stream.height : 0
                            }
                            visible: (tile.serial > 0 || tile.node > 0) && !tile.failed
                            // v6 serial is stable across aggressive PipeWire node-id
                            // reuse. Never let the later `created(node)` event replace
                            // an already-bound serial stream; nodeId is pre-v6 fallback.
                            objectSerial: tile.serial > 0 ? tile.serial : 0
                            nodeId: tile.serial > 0 ? 0 : (tile.node > 0 ? tile.node : 0)
                        }
                    }

                    // app icon placeholder: shown until frames flow
                    // (forever, if the stream failed)
                    Image {
                        x: panel.snap((frame.width - width) / 2)
                        y: panel.snap((frame.height - height) / 2)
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
                }

                // The title row, QuickLook style: the window's buttons over the
                // start of the title while the tile is hovered. The title keeps
                // the row's full width; under the buttons it is erased in a
                // feathered pill (shaders/title.frag) as they fade in.
                Item {
                    id: titleRow
                    y: panel.titleOnTop ? 0 : panel.tileH + panel.titleGap
                    width: panel.tileW
                    height: panel.titleH

                    Text {
                        id: titleText
                        y: panel.snap((titleRow.height - height) / 2)
                        width: parent.width
                        height: panel.titleTextH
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
                        layer.effect: ShaderEffect {
                            property size size: Qt.size(titleText.width, titleText.height)
                            // The buttons' pill, proud of them by about a
                            // character's width.
                            property rect pill: Qt.rect(buttons.x - panel.pillReach, 0, buttons.width + 2 * panel.pillReach, titleText.height)
                            property real feather: 10
                            property real erase: buttons.opacity
                            property real contrast: panel.titleContrast
                            property real brightness: panel.titleBrightness
                            fragmentShader: "qrc:/shaders/title.frag.qsb"
                        }
                        elide: Text.ElideMiddle
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }

                    Row {
                        id: buttons
                        readonly property bool hovered: closeButton.hovered || minimizeButton.hovered
                            || maximizeButton.hovered
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: panel.buttonGap
                        opacity: tileHover.hovered ? 1 : 0
                        visible: opacity > 0
                        Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }

                        WindowButton {
                            id: closeButton
                            kind: "close"
                            allowed: tile.closeable
                            onActivated: host.closeWindow(tile.uuid)
                        }
                        // QuickLook's order: close, zoom, then minimize.
                        WindowButton {
                            id: maximizeButton
                            kind: tile.maximized ? "restore" : "maximize"
                            allowed: tile.maximizable
                            onActivated: host.toggleMaximized(tile.uuid)
                        }
                        // Minimized windows get Unminimize in its place.
                        WindowButton {
                            id: minimizeButton
                            kind: tile.minimized ? "unminimize" : "minimize"
                            allowed: tile.minimized || tile.minimizable
                            onActivated: host.toggleMinimized(tile.uuid)
                        }
                    }
                }
            }
        }
    }
}
