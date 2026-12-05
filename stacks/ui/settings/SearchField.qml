import QtQuick
import Surfboard.Stacks.Native
import "controls"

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
//    22 % white fill, a light rim along the top and bottom that fades out
//    round the caps, and a dark hairline down the sides.
// Focused, a soft accent ring shows outside the pill, as Settings' text
// fields have. Escape clears the text, then leaves (`leave`); Down goes on to
// the results (`down`); Return is `accepted`.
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

    function focusField() {
        input.forceActiveFocus(Qt.ShortcutFocusReason);
        input.selectAll();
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
    property real glowTime: TouchGlow.releaseTime
    readonly property var glow: glowHeld ? TouchGlow.press(glowTime, glowFrom)
                                         : TouchGlow.release(glowTime, glowFrom)
    function glowPlace(p) { glowAt = Qt.point(p.x + pill.bleed, p.y + pill.bleed); }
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
        from: 0; to: field.glowHeld ? TouchGlow.pressTime : TouchGlow.releaseTime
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
    function hoverPlace(p) { hoverAt = Qt.point(p.x + pill.bleed, p.y + pill.bleed); }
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

    // The focus ring's strength, eased as Settings' text fields' (120 ms).
    property real focusShown: input.activeFocus ? 1 : 0
    Behavior on focusShown { NumberAnimation { duration: 120; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }

    GlassCapsule {
        id: pill
        // room for the focus ring outside the pill
        readonly property real bleed: 5
        x: -bleed; y: -bleed
        width: field.width + 2 * bleed; height: field.height + 2 * bleed
        // The capsule's outline 1 px outside the fill, as the Grid pill's
        // (TooltipStyle's inset): the fill is the field's box and the ring
        // sits on its edge, where the reference's outline is.
        inset: 1
        first: Qt.rect(bleed - inset, bleed - inset, field.width + 2 * inset, field.height + 2 * inset)
        cornerExponent: 2.03
        capReach: 1.18
        capJunctionExponent: 2.44
        // Plain: macOS's 22 % white read washed out over Settings' darker
        // sidebar (user); fill and light are scaled back together.
        fillColor: field.glass ? Qt.rgba(1, 1, 1, 0.1) : Qt.rgba(1, 1, 1, 0.13)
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
        glowRadius: 13 * field.glow.spread
        glowStrength: field.glass ? field.glow.light : 0
        glowColor: Qt.rgba(1, 1, 1, 0.12)
        hoverCenter: field.hoverAt
        hoverRadius: 13 * field.hoverGlow.spread
        hoverStrength: field.glass ? 0.5 * field.hoverGlow.light : 0
        focusWidth: 3
        focusColor: Qt.rgba(Style.accentSoft.r, Style.accentSoft.g, Style.accentSoft.b,
                            Style.accentSoft.a * field.focusShown)
    }

    // macOS's magnifier: 12.5 px of ink 10 px in, centred as macOS centres
    // it in its 28 px field (the glyph's 20 px box holds 15.5 px of ink,
    // stroke included, from 2.25 px in). Drawn
    // opaque in a layer on the device grid and faded as a whole: its ring
    // and handle are two strokes, which Qt blends each on its own where they
    // meet.
    HeaderGlyph {
        kind: "search"
        width: 16; height: 16
        x: field.snap(10 - 1.8)
        y: field.snap((field.height - 28) / 2 + 8.25 - 1.8)
        color: "white"
        opacity: field.glass ? 0.6 : 0.55
        layer.enabled: true
    }

    TextInput {
        id: input
        x: 28
        // capitals centred (macOS sets them a little low, which read low:
        // user), on a whole device px
        y: field.snap(field.height / 2 + Style.searchCapHeight / 2) - baselineOffset
        width: clearButton.x - x - 2
        clip: true
        color: Style.inkHi
        selectionColor: Style.accent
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
            width: 14; height: 14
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

    // Over everything, taking nothing: the glows follow the pointer here
    // (passive grabs; the press goes on to the text or the clear button), and
    // the whole pill but the clear button shows the text cursor.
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
            onActiveChanged: active ? field.glowPress(point.position) : field.glowRelease()
            onPointChanged: if (active) field.glowPlace(point.position)
        }
        // A press on the pill outside the text (the magnifier, the ends)
        // focuses the field, as macOS's does.
        TapHandler {
            gesturePolicy: TapHandler.DragThreshold
            grabPermissions: PointerHandler.TakeOverForbidden
            onTapped: eventPoint => {
                if (!input.activeFocus && !(clearButton.shown && eventPoint.position.x >= clearButton.x))
                    input.forceActiveFocus(Qt.MouseFocusReason);
            }
        }
    }
}
