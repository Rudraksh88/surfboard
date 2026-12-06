import QtQuick
import Surfboard.Stacks.Native
import "controls"
import "lib/press-bounce.mjs" as Bounce
import "lib/glass-drag.mjs" as Drag
import "lib/content-ride.mjs" as Ride

// The sidebar's search field (docs/settings-search.md): a pill under the
// wordmark, as tall as the sidebar's rows (32; macOS's is 28, which read thin:
// user), with its magnifier, placeholder and clear button where macOS puts
// them. One shader draws either look (GlassCapsule, glassblob.frag), on caps
// fitted to the user's macOS 26 reference shots (n 2.03, reach 1.18, junction
// 2.44: within 0.06 device px of the Grid pill's):
//  - `glass` (the dock's Glass outline style): the Grid header pill's glass,
//    its bell rim (over the straight span, glass-light), its ring, and its
//    hover glow and touch glow with the release ripple (TouchGlow.js), but no
//    lens and no backdrop blur: the window is blurred already.
//  - otherwise macOS's dark sidebar field, measured from the reference: a
//    light rim along the top and bottom that fades out round the caps, and a
//    dark hairline down the sides.
// Both share one fill, which lights up a little while the field has focus
// (no focus ring: user), and a press grows the pill and bounces it back
// (lib/press-bounce.mjs, the Grid pill's swell spring). Dragged, the glass
// pill follows the pointer, stretching along the drag and thinning across it
// up to its reach as the pointer reaches the window's edge, and wobbles home
// on release (lib/glass-drag.mjs, after iOS 26's Liquid Glass). While empty and
// unfocused it shows its shortcut, `/`, at the right end. Escape clears the
// text, then leaves (`leave`); Down goes on to the results (`down`); Return
// is `accepted`.
Item {
    id: field

    property bool glass: false
    property alias text: input.text
    readonly property alias input: input
    readonly property bool focused: input.activeFocus
    signal accepted()
    signal down()
    signal leave()

    implicitWidth: 219
    implicitHeight: 32

    // Ctrl+F and `/`: focus, select the query, and bounce as a tap does.
    function focusField() {
        input.forceActiveFocus(Qt.ShortcutFocusReason);
        input.selectAll();
        bounceTap();
    }
    // back from the results: the caret at the end, the query kept whole
    function focusEnd() {
        input.forceActiveFocus(Qt.OtherFocusReason);
        input.deselect();
        input.cursorPosition = input.length;
    }
    function clear() {
        input.clear();
    }

    readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
    function snap(v) { return Math.round(v * dpr) / dpr; }

    // The touch glow (TouchGlow.js), as the Grid pill's (HeaderActions.qml):
    // a press lights the glass under the pointer and the light follows it;
    // letting go spreads it out as it fades.
    property point glowAt: Qt.point(0, 0)
    property bool glowHeld: false
    property real glowFrom: 0
    // The release's ripple runs 1.24 x the Grid pill's time: visible 516 ms
    // instead of 416 (user: 100 ms longer), as wide at its widest.
    readonly property real rippleSlow: 1.24
    property real glowTime: TouchGlow.releaseTime * rippleSlow
    readonly property var glow: glowHeld ? TouchGlow.press(glowTime, glowFrom)
                                         : TouchGlow.release(glowTime / rippleSlow, glowFrom)
    // into the glass's own coordinates (the bounce scales it alone)
    function glowPlace(p) { glowAt = pill.mapFromItem(field, p.x, p.y); }
    function glowPress(p) {
        glowFrom = glow.light;
        glowPlace(p);
        glowHeld = true;
        glowClock.restart();
    }
    function glowRelease() {
        if (!glowHeld) return;
        glowFrom = glow.light;
        glowHeld = false;
        glowClock.restart();
    }
    NumberAnimation {
        id: glowClock
        target: field; property: "glowTime"
        from: 0; to: field.glowHeld ? TouchGlow.pressTime : TouchGlow.releaseTime * field.rippleSlow
        duration: to * 1000
    }
    // Hovered, the same glow fainter: it comes up under the arriving pointer,
    // follows it, and fades where it is as the pointer leaves.
    readonly property bool hoverHeld: field.glass && hover.hovered
    property point hoverAt: Qt.point(0, 0)
    property real hoverFrom: 0
    property real hoverTime: TouchGlow.releaseTime
    property bool hoverWas: false
    readonly property var hoverGlow: hoverHeld ? TouchGlow.press(hoverTime, hoverFrom)
                                               : TouchGlow.leave(hoverTime, hoverFrom)
    function hoverPlace(p) { hoverAt = pill.mapFromItem(field, p.x, p.y); }
    onHoverHeldChanged: {
        if (hoverHeld) hoverPlace(hover.point.position);
        hoverFrom = hoverWas ? TouchGlow.press(hoverTime, hoverFrom).light : TouchGlow.leave(hoverTime, hoverFrom).light;
        hoverWas = hoverHeld;
        hoverClock.restart();
    }
    // Always the release's length (HeaderActions: a clock bound to the
    // binding's state stopped a fade at the press's 90 ms).
    NumberAnimation {
        id: hoverClock
        target: field; property: "hoverTime"
        from: 0; to: TouchGlow.releaseTime
        duration: TouchGlow.releaseTime * 1000
    }

    // Focus, eased as Settings' text fields' ring was (120 ms).
    property real focusShown: input.activeFocus ? 1 : 0
    Behavior on focusShown { NumberAnimation { duration: 120; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }

    // The grow bounce: a press springs the pill's scale up, letting go
    // springs it back; a focus from the keyboard holds it as a short tap
    // would. The frame clock runs only while it moves.
    property var bounce: Bounce.create()
    property bool pointerHeld: false
    property bool tapHeld: false
    readonly property bool bounceHeld: pointerHeld || tapHeld
    property bool bouncing: false
    onBounceHeldChanged: bouncing = true
    function bouncePress(held) {
        pointerHeld = held;
    }
    function bounceTap() {
        tapHeld = true;
        tapRelease.restart();
    }
    Timer {
        id: tapRelease
        interval: Bounce.TAP_HOLD * 1000
        onTriggered: field.tapHeld = false
    }
    FrameAnimation {
        running: field.bouncing
        onTriggered: {
            const goal = Bounce.target(field.bounceHeld);
            field.bounce = Bounce.step(field.bounce, Math.min(frameTime, 0.05), goal);
            if (Bounce.atRest(field.bounce, goal)) {
                field.bounce = { scale: goal, velocity: 0 };
                field.bouncing = false;
            }
            field.rideScale();
        }
    }

    // The contents ride the glass's motion while it is held and on its way
    // home, not its recoil and tail (lib/content-ride.mjs): those moved the
    // text and the magnifier by fractions of a device px for many frames
    // after the glass had all but settled (user). Within a quarter device px
    // of rest they are home: for the scale, a quarter px at the pill's ends.
    property var scaleRide: Ride.create()
    property real contentScale: 1
    function rideScale() {
        const r = Ride.ride(scaleRide, bounce.scale, 1, bounceHeld, 0.25 / dpr / (width / 2));
        scaleRide = r.state;
        contentScale = r.shown;
    }
    property var shiftRideX: Ride.create()
    property var shiftRideY: Ride.create()
    property real contentShiftX: 0
    property real contentShiftY: 0
    function rideShift() {
        const shape = Drag.shape(drag, width, height);
        const x = Ride.ride(shiftRideX, shape.shiftX, 0, dragHeld, 0.25 / dpr);
        const y = Ride.ride(shiftRideY, shape.shiftY, 0, dragHeld, 0.25 / dpr);
        shiftRideX = x.state;
        shiftRideY = y.state;
        contentShiftX = x.shown;
        contentShiftY = y.shown;
    }

    // The drag's stretch (glass only): the pointer's travel since the press,
    // over the room to the window's edge that way, pulls the glass through a
    // spring; the capsule the shader draws is its shape, and the contents
    // ride its follow.
    property var drag: Drag.create()
    property point dragFrom: Qt.point(0, 0)
    property point dragAt: Qt.point(0, 0)
    // the press's distance to the window's edges: the stretch peaks as the
    // pointer reaches one (user)
    property var dragRoom: ({ left: 1, right: 1, up: 1, down: 1 })
    function measureRoom(p) {
        const win = Window.window;
        const at = mapToItem(null, p.x, p.y);
        dragRoom = win ? { left: at.x, right: win.width - at.x, up: at.y, down: win.height - at.y }
                       : { left: 1, right: 1, up: 1, down: 1 };
    }
    readonly property bool dragHeld: field.glass && field.pointerHeld
    property bool dragging: false
    readonly property var dragShape: Drag.shape(drag, width, height)
    FrameAnimation {
        running: field.dragging
        onTriggered: {
            const goal = Drag.target(field.dragHeld, field.dragAt.x - field.dragFrom.x, field.dragAt.y - field.dragFrom.y,
                                     field.dragRoom);
            field.drag = Drag.step(field.drag, Math.min(frameTime, 0.05), goal);
            if (!field.dragHeld && Drag.atRest(field.drag, goal)) {
                field.drag = Drag.create();
                field.dragging = false;
            }
            field.rideShift();
        }
    }

    GlassCapsule {
        id: pill
        // room for the drag's stretch and the outline's antialiasing
        readonly property real bleed: 18
        x: -bleed; y: -bleed
        width: field.width + 2 * bleed; height: field.height + 2 * bleed
        // The capsule's outline 1 px outside the fill, as the Grid pill's
        // (TooltipStyle's inset): the fill is the field's box and the ring
        // sits on its edge, where the reference's outline is.
        inset: 1
        // the bounce's grow, about the field's centre: the glass alone
        transform: Scale {
            origin.x: pill.bleed + field.width / 2
            origin.y: pill.bleed + field.height / 2
            xScale: field.bounce.scale
            yScale: field.bounce.scale
        }
        first: Qt.rect(bleed - inset + field.dragShape.x, bleed - inset + field.dragShape.y,
                       field.dragShape.width + 2 * inset, field.dragShape.height + 2 * inset)
        cornerExponent: 2.03
        capReach: 1.18
        capJunctionExponent: 2.44
        // One fill for both looks, the glass's 0.1 brought down a little,
        // lit up a little with focus (user). (Plain first had macOS's 22 %,
        // which read washed out over Settings' darker sidebar.)
        fillColor: Qt.rgba(1, 1, 1, 0.08 + 0.04 * field.focusShown)
        // Glass: GridStyle's pill glass, its glow reach scaled to this
        // height (8 of 44 px there), with glass-light's bell.
        bellRim: field.glass ? 1 : 0
        bellSpan: 1
        // the light where the caps begin, a little up from glass-light's
        // 0.45 (user)
        bellEnds: 0.55
        bellPeak: 1.15
        bellFalloff: 3.5
        rimDepth: field.glass ? 0.8 : 1
        rimLight: field.glass ? 0.24 : 0.2
        deepDepth: 5
        deepLight: field.glass ? 0.07 : 0.03
        outerWidth: field.glass ? 0.75 : 2 / 3
        outerOpacity: field.glass ? 0.4 : 0.6
        outerCenterStrength: field.glass ? 0.34 : 0
        ringFadeAngle: (field.glass ? 55 : 20) * Math.PI / 180
        glowCenter: field.glowAt
        // Brighter and wider than the Grid pill's (0.12, 13 px here at first,
        // which read faint: user): a press lights 0.2 white over a Gaussian of
        // 18 px, visible (2 codes up) 92 px across, and a tap's ripple
        // spreads to 199 px, 91 % of the pill, 155 ms after the release.
        glowRadius: 18 * field.glow.spread
        glowStrength: field.glass ? field.glow.light : 0
        glowColor: Qt.rgba(1, 1, 1, 0.2)
        hoverCenter: field.hoverAt
        // the hover's: 0.55 of the press (0.5 at first), 83 px across
        hoverRadius: 18 * field.hoverGlow.spread
        hoverStrength: field.glass ? 0.55 * field.hoverGlow.light : 0
        // A click's ripple spreading through the hover glow kinked where the
        // two crossed (the brighter showing), a dark band travelling out
        // (user); their 3-norm bends there instead, and adds nothing where
        // either glow is alone.
        glowBlend: 3
    }

    // The contents: the bounce's grow and the drag's follow (not its
    // stretch: text is never stretched), as they ride them (above).
    Item {
        id: contents
        anchors.fill: parent
        transform: [
            Scale {
                origin.x: field.width / 2
                origin.y: field.height / 2
                xScale: field.contentScale
                yScale: field.contentScale
            },
            Translate { x: field.contentShiftX; y: field.contentShiftY }
        ]

        // macOS's magnifier, 12.5 px of ink, its ink centred on the pill's
        // height and under the sidebar's section icons (their 16 px boxes'
        // centres, 18 px into the pill: user). The glyph's 16 px box holds its
        // ink from 1.8 to 14.2 px, so the box centre is the ink's. Drawn opaque
        // in a layer on the device grid and faded as a whole: its ring and handle
        // are two strokes, which Qt blends each on its own where they meet.
        HeaderGlyph {
            kind: "search"
            width: 16; height: 16
            x: field.snap(18 - width / 2)
            y: field.snap((field.height - height) / 2)
            color: "white"
            opacity: field.glass ? 0.6 : 0.55
            layer.enabled: true
        }

        // A press anywhere on the pill outside the text (the magnifier, the ends,
        // above and below the text's line) focuses the field on the press, as
        // macOS's does, and takes the press: the window's "a press on nothing
        // takes focus from a text field" (SettingsWindow's TapHandler) must not
        // see it, or a focused field lost its focus for the press and flashed
        // its `/` and its unlit fill under the bounce (user).
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.IBeamCursor
            onPressed: input.forceActiveFocus(Qt.MouseFocusReason)
        }

        // The selection's highlight, centred on the pill: Qt draws its own on
        // the text's line box, which hangs below the capitals the text is
        // centred by (0.72 px low, measured: user). Behind the text, clipped
        // to the input's box across.
        Item {
            x: input.x
            width: input.width
            height: field.height
            clip: true
            Rectangle {
                readonly property var from: (input.text, input.selectionStart, input.cursorRectangle, input.positionToRectangle(input.selectionStart))
                readonly property var to: (input.text, input.selectionEnd, input.cursorRectangle, input.positionToRectangle(input.selectionEnd))
                visible: input.selectionEnd > input.selectionStart
                x: from.x
                width: to.x - from.x
                height: input.height
                y: field.snap((field.height - height) / 2)
                color: Style.accent
            }
        }

        TextInput {
            id: input
            // macOS's gap after the magnifier's ink
            x: 30
            // capitals centred (macOS sets them a little low, which read low:
            // user), on a whole device px
            y: field.snap(field.height / 2 + Style.searchCapHeight / 2) - baselineOffset
            width: clearButton.x - x - 2
            clip: true
            color: Style.inkHi
            // drawn centred above (the line box's own hung low)
            selectionColor: "transparent"
            selectedTextColor: "white"
            renderType: Text.QtRendering
            font.family: Style.fontUi
            font.pixelSize: Style.searchSize
            font.hintingPreference: Font.PreferNoHinting
            activeFocusOnTab: true
            Keys.onReturnPressed: field.accepted()
            Keys.onEnterPressed: field.accepted()
            Keys.onEscapePressed: {
                if (text !== "") text = "";
                else field.leave();
            }
            Keys.onDownPressed: field.down()
            Keys.onUpPressed: cursorPosition = 0

            Text {
                visible: input.text === ""
                width: input.width
                text: "Search"
                color: field.glass ? Qt.rgba(1, 1, 1, 0.45) : Qt.rgba(1, 1, 1, 0.49)
                renderType: Text.QtRendering
                font: input.font
                elide: Text.ElideRight
            }
        }

        // The shortcut, in the placeholder's style, where the clear button
        // appears: while the field is empty and unfocused.
        Text {
            text: "/"
            x: field.snap(clearButton.x + (clearButton.width - implicitWidth) / 2)
            // centred by its own ink, not the text's baseline; unsnapped (the
            // grid's nearest rows left it a third of a px off either way, and
            // a thin diagonal in distance-field text takes a fractional row)
            y: field.height / 2 + Style.searchSlashMiddle - baselineOffset
            color: field.glass ? Qt.rgba(1, 1, 1, 0.45) : Qt.rgba(1, 1, 1, 0.49)
            renderType: Text.QtRendering
            font: input.font
            opacity: input.text === "" && !input.activeFocus ? 1 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
        }

        // Clear: appears with text, at the pill's right end.
        Item {
            id: clearButton
            readonly property bool shown: input.text !== ""
            width: 24; height: field.height
            x: field.width - width - 3
            opacity: shown ? 1 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
            HeaderGlyph {
                kind: "clear"
                // 14 px, to an even number of device px (22 at 1.5), so it
                // centres on the pill on the device grid (21 sat 0.33 px low)
                width: 2 * Math.round(7 * field.dpr) / field.dpr; height: width
                x: field.snap((parent.width - width) / 2)
                y: field.snap((parent.height - height) / 2)
                color: clearArea.containsMouse ? Qt.rgba(1, 1, 1, 0.75) : Qt.rgba(1, 1, 1, 0.5)
            }
            MouseArea {
                id: clearArea
                anchors.fill: parent
                enabled: clearButton.shown
                hoverEnabled: true
                cursorShape: Qt.ArrowCursor
                onClicked: {
                    input.clear();
                    input.forceActiveFocus();
                }
            }
        }
    }

    // Over everything, taking nothing: the glows and the bounce follow the
    // pointer here (passive grabs; the press goes on to the text, the clear
    // button or the pill's press area), and the whole pill but the clear
    // button shows the text cursor.
    Item {
        anchors.fill: parent
        HoverHandler {
            id: hover
            cursorShape: clearButton.shown && point.position.x >= clearButton.x ? Qt.ArrowCursor : Qt.IBeamCursor
            onPointChanged: if (hovered) field.hoverPlace(point.position)
        }
        PointHandler {
            id: press
            acceptedButtons: Qt.LeftButton
            onActiveChanged: {
                if (active) field.glowPress(point.position);
                else field.glowRelease();
                if (active) {
                    field.dragFrom = field.dragAt = point.pressPosition;
                    field.measureRoom(point.pressPosition);
                }
                field.bouncePress(active);
                field.dragging = field.glass;
            }
            onPointChanged: {
                if (!active) return;
                field.glowPlace(point.position);
                field.dragAt = point.position;
            }
        }
    }
}
