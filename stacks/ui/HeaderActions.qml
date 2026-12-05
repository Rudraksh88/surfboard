import QtQuick
import QtQuick.Effects
import "surfaces"
import "SplitMotion.js" as SplitMotion
// TouchGlow.js and HeaderGlyph, shared with Settings' search field
import Surfboard.Stacks.Native

// The Grid header's right side, after the user's mockup: a glass pill with
// Open in file manager and Search. Search splits it into a folder button and a
// search field (one GlassBlob, two capsules): at rest the folder capsule sits
// inside the pill, so their union is the pill; opening springs it out to the
// left while the field widens, stretching a liquid bridge until it parts
// (SplitMotion.js); closing merges them back. The search glyph blurs and fades
// out as the field's own contents blur in. Geometry at 1.5 scale from the
// mockup, the pill narrowed towards macOS 26's nav pills: 96 x 44 (they are
// twice as wide as tall, 88 here, which crowded the glyphs; the mockup's 100
// read wide: user), 25 and 23 px glyphs centred glyphInset px in from either
// end, as far apart as the mockup's.
Item {
    id: actions
    property bool searchOpen: false
    // How far this item's own place is off the device grid, negated (the
    // Grid's snap(y) - y): the blur layers below sit that much lower, their
    // contents that much higher, so the layers are whole device pixels on
    // the grid and at blur 0 match their plain contents.
    property real deviceShiftY: 0
    property alias text: input.text
    property int fieldWidth: 260
    readonly property int pillWidth: 96
    readonly property real glyphInset: 27
    readonly property int size: 44
    readonly property int gap: 8
    readonly property bool inputFocused: input.activeFocus
    // The glass item (the pill with room for the folder's overshoot) and its
    // silhouette, for the blur behind it (surfaces/HeaderBackdrop.qml), which
    // needs only the silhouette's extent in the item: its capsules at rest,
    // the whole item while they move.
    readonly property rect glassRect: Qt.rect(glass.x, glass.y, glass.width, glass.height)
    readonly property alias silhouette: silhouette
    readonly property rect silhouetteExtent: {
        if (moving) return Qt.rect(0, 0, glass.width, glass.height);
        const a = glass.first, b = glass.second.width > 0 ? glass.second : glass.first;
        const x = Math.min(a.x, b.x), y = Math.min(a.y, b.y);
        return Qt.rect(x, y, Math.max(a.x + a.width, b.x + b.width) - x, Math.max(a.y + a.height, b.y + b.height) - y);
    }
    signal openFolder()
    signal textEdited(string text)
    signal activate()
    // Down, Tab or Backtab in the field: back to the results.
    signal leave()
    // Escape in an empty open field: back to the results, which closes it
    // (see the field's onActiveFocusChanged) without selecting anything.
    signal returnFocus()
    // Escape with nothing left to clear and the field closed.
    signal dismissed()
    // Escape clears several marked Grid items before the search.
    property bool itemsMarked: false
    signal unmarkItems()
    width: size + gap + fieldWidth
    height: size

    function openSearch() { searchOpen = true; input.forceActiveFocus(); }
    function type(characters) { openSearch(); input.text += characters; }
    // Escape's first stage and the clear button's follow-up when leaving.
    function clearAndClose() { input.clear(); searchOpen = false; }
    // A new opening starts closed and empty, without animating.
    function reset() {
        input.clear();
        searchOpen = false;
        motion = SplitMotion.create(false, geometry);
        moving = false;
        frame++;
    }

    // Spring state, stepped by the frame clock while anything moves; `frame`
    // re-evaluates the shapes after each step.
    readonly property var geometry: ({ width: width, pill: pillWidth, size: size, field: fieldWidth,
                                       exponent: glass.cornerExponent, reach: glass.capReach,
                                       junction: glass.capJunctionExponent })
    property var motion: null
    property bool moving: false
    property int frame: 0
    readonly property var shape: {
        frame;
        return SplitMotion.shapes(motion || SplitMotion.create(searchOpen, geometry), geometry);
    }
    Component.onCompleted: motion = SplitMotion.create(searchOpen, geometry)
    // Opening progress, 0 closed .. 1 open, for the fades.
    readonly property real morph: Math.max(0, Math.min(1, shape.progress))
    function smooth(a, b, t) { const x = Math.max(0, Math.min(1, (t - a) / (b - a))); return x * x * (3 - 2 * x); }
    readonly property real searchGlyphOpacity: 1 - smooth(0, 0.6, morph)
    readonly property real fieldOpacity: smooth(0.35, 1, morph)
    function lerp(a, b, t) { return a + (b - a) * t; }
    readonly property bool morphing: moving

    // The touch glow (TouchGlow.js): a press lights the glass under the
    // pointer and the light follows it; letting go spreads it out as it
    // fades. Only the folder's capsule once it has parted from the field.
    property point glowAt: Qt.point(0, 0)
    property bool glowHeld: false
    property real glowFrom: 0
    property real glowTime: TouchGlow.releaseTime
    property int glowCapsule: 0
    readonly property var glow: glowHeld ? TouchGlow.press(glowTime, glowFrom)
                                         : TouchGlow.release(glowTime, glowFrom)
    function glowPlace(item, x, y) {
        const p = item.mapToItem(glass, x, y);
        glowAt = Qt.point(p.x, p.y);
    }
    function glowPress(item, x, y, capsule) {
        glowFrom = glow.light;
        glowPlace(item, x, y);
        glowCapsule = capsule;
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
        target: actions; property: "glowTime"
        from: 0; to: actions.glowHeld ? TouchGlow.pressTime : TouchGlow.releaseTime
        duration: to * 1000
    }
    // Hovered, the same glow fainter (GridStyle.pillHoverGlow): it comes up
    // under the pointer as it arrives over the folder or search, as a press's
    // does, follows it, and fades where it is as the pointer leaves. A press
    // outshines it where both light the glass.
    readonly property bool hoverHeld: folderArea.containsMouse || searchArea.containsMouse
    property point hoverAt: Qt.point(0, 0)
    property real hoverFrom: 0
    property real hoverTime: TouchGlow.releaseTime
    property int hoverCapsule: 0
    readonly property var hover: hoverHeld ? TouchGlow.press(hoverTime, hoverFrom)
                                           : TouchGlow.leave(hoverTime, hoverFrom)
    function hoverPlace(item, x, y, capsule) {
        const p = item.mapToItem(glass, x, y);
        hoverAt = Qt.point(p.x, p.y);
        hoverCapsule = capsule;
    }
    property bool hoverWas: false
    onHoverHeldChanged: {
        // From the arriving pointer, or the light where it left.
        if (folderArea.containsMouse) hoverPlace(folderArea, folderArea.mouseX, folderArea.mouseY, folderCapsule());
        else if (searchArea.containsMouse) hoverPlace(searchArea, searchArea.mouseX, searchArea.mouseY, 0);
        hoverFrom = hoverWas ? TouchGlow.press(hoverTime, hoverFrom).light : TouchGlow.leave(hoverTime, hoverFrom).light;
        hoverWas = hoverHeld;
        hoverClock.restart();
    }
    function folderCapsule() { return shape.folderShare > 0.5 ? 1 : 0; }
    // Always the release's length (a press holds once full): hoverHeld is a
    // binding, and its change handler can run before a `to` bound to it
    // updates, which stopped a fade at the press's 90 ms.
    NumberAnimation {
        id: hoverClock
        target: actions; property: "hoverTime"
        from: 0; to: TouchGlow.releaseTime
        duration: TouchGlow.releaseTime * 1000
    }

    onSearchOpenChanged: {
        moving = true;
        if (!searchOpen && input.activeFocus) actions.leave();
    }
    // A size change at rest jumps to the new rest shape (after the binding
    // pass that changed it).
    onGeometryChanged: Qt.callLater(() => {
        if (moving || !motion) return;
        motion = SplitMotion.create(searchOpen, geometry);
        frame++;
    })
    FrameAnimation {
        running: actions.moving
        onTriggered: {
            // Clamp a long stall so a hitch cannot fling the springs.
            if (!actions.motion) actions.motion = SplitMotion.create(!actions.searchOpen, actions.geometry);
            SplitMotion.step(actions.motion, Math.min(frameTime, 0.05), actions.searchOpen, actions.geometry);
            if (SplitMotion.atRest(actions.motion, actions.searchOpen, actions.geometry)) {
                SplitMotion.settle(actions.motion, actions.searchOpen, actions.geometry);
                actions.moving = false;
            }
            actions.frame++;
        }
    }

    GlassBlob {
        id: glass
        // Room for the folder's overshoot and squash beyond the resting pill.
        readonly property real bleedX: 40
        readonly property real bleedY: 8
        function place(r) { return Qt.rect(r.x + bleedX, r.y + bleedY, r.width, r.height); }
        readonly property var span: actions.shape.bridge
        x: -bleedX; y: -bleedY
        width: actions.width + bleedX * 2; height: actions.height + bleedY * 2
        fillColor: GridStyle.pillFillColor
        cornerExponent: GridStyle.pillCornerExponent
        capReach: GridStyle.pillCapReach
        capJunctionExponent: GridStyle.pillCapJunctionExponent
        // The Grid panel's light (PlatePanel.qml), with the pill's own glass.
        bellRim: 1
        rimDepth: GridStyle.pillRimDepth
        rimLight: GridStyle.pillRimLight
        deepDepth: GridStyle.pillGlowDepth
        deepLight: GridStyle.pillGlowLight
        bellFalloff: GridStyle.pillGlowFalloff
        outerWidth: GridStyle.pillRingWidth
        outerOpacity: GridStyle.pillRingOpacity
        outerCenterStrength: GridStyle.pillRingCenterStrength
        ringFadeAngle: GridStyle.pillRingFadeAngle
        first: place(actions.shape.folder)
        second: place(actions.shape.field)
        bridge: Qt.vector4d(span.x1 + bleedX, span.x2 + bleedX, span.x + bleedX, span.height)
        bridgeRadius: span.radius
        melt: actions.shape.melt
        meltRadius: actions.shape.meltRadius
        pillMerge: actions.shape.pillMerge
        firstSlack: actions.shape.folderSlack
        facingCircle: actions.shape.facingCircle
        firstShare: actions.shape.folderShare
        neckY: actions.shape.neckY + bleedY
        glowCenter: actions.glowAt
        glowRadius: GridStyle.pillTouchGlowRadius * actions.glow.spread
        glowStrength: actions.glow.light
        glowColor: GridStyle.pillTouchGlowColor
        glowCapsule: actions.glowCapsule
        hoverCenter: actions.hoverAt
        hoverRadius: GridStyle.pillTouchGlowRadius * actions.hover.spread
        hoverStrength: GridStyle.pillHoverGlow * actions.hover.light
        hoverCapsule: actions.hoverCapsule
    }
    // Rendered only into HeaderBackdrop's mask.
    GlassBlob {
        id: silhouette
        visible: false
        coverageOnly: 1
        cornerExponent: glass.cornerExponent
        capReach: glass.capReach
        capJunctionExponent: glass.capJunctionExponent
        x: glass.x; y: glass.y; width: glass.width; height: glass.height
        first: glass.first; second: glass.second
        bridge: glass.bridge; bridgeRadius: glass.bridgeRadius
        melt: glass.melt; meltRadius: glass.meltRadius; neckY: glass.neckY
        pillMerge: glass.pillMerge
        firstSlack: glass.firstSlack
        facingCircle: glass.facingCircle
    }

    // Open in file manager: the folder capsule (the pill's left end at rest).
    // Its glyph rides the capsule and squashes with it.
    Item {
        x: actions.shape.folder.x + actions.shape.folder.width / 2 - actions.size / 2
        width: actions.size; height: actions.size
        HeaderGlyph {
            kind: "folder"
            width: 25; height: 25
            // On the folder's circle's centre once apart.
            x: actions.lerp(actions.glyphInset, actions.size / 2, actions.morph) - width / 2
            y: (parent.height - height) / 2
            transform: Scale {
                origin.x: 12.5; origin.y: 12.5
                xScale: actions.shape.folderScaleX; yScale: actions.shape.folderScaleY
            }
            scale: folderArea.pressed ? 0.88 : 1
            opacity: folderArea.containsMouse ? 1 : 0.92
            Behavior on scale { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
        }
        MouseArea {
            id: folderArea
            anchors.fill: parent
            hoverEnabled: true
            onClicked: actions.openFolder()
            onPressed: mouse => actions.glowPress(folderArea, mouse.x, mouse.y, actions.folderCapsule())
            onPositionChanged: mouse => {
                actions.hoverPlace(folderArea, mouse.x, mouse.y, actions.folderCapsule());
                if (pressed) actions.glowPlace(folderArea, mouse.x, mouse.y);
            }
            onReleased: actions.glowRelease()
            onCanceled: actions.glowRelease()
        }
    }

    // Search: the pill's right end while closed. Its blur layer is on this
    // item, a whole number of device pixels at a whole-pixel place, so at blur
    // 0 it matches the plain glyph (a 23 px glyph's own layer, 34.5 device px
    // at 1.5, softened it the frame it turned on).
    Item {
        x: actions.width - actions.pillWidth / 2 - 6
        y: actions.deviceShiftY
        width: actions.pillWidth / 2 + 6; height: actions.size
        visible: actions.searchGlyphOpacity > 0
        layer.enabled: actions.morphing
        layer.effect: MultiEffect { blurEnabled: true; blurMax: 12; blur: Math.min(1, actions.morph * 1.6) }
        HeaderGlyph {
            kind: "search"
            width: 23; height: 23
            x: parent.width - actions.glyphInset - width / 2
            y: (parent.height - height) / 2 - actions.deviceShiftY
            scale: searchArea.pressed ? 0.88 : 1
            opacity: actions.searchGlyphOpacity * (searchArea.containsMouse ? 1 : 0.92)
            Behavior on scale { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
        }
        MouseArea {
            id: searchArea
            anchors.fill: parent
            enabled: !actions.searchOpen
            hoverEnabled: true
            onClicked: actions.openSearch()
            onPressed: mouse => actions.glowPress(searchArea, mouse.x, mouse.y, 0)
            onPositionChanged: mouse => {
                actions.hoverPlace(searchArea, mouse.x, mouse.y, 0);
                if (pressed) actions.glowPlace(searchArea, mouse.x, mouse.y);
            }
            onReleased: actions.glowRelease()
            onCanceled: actions.glowRelease()
        }
    }

    // The field's contents: magnifier, text, placeholder, clear button.
    Item {
        id: field
        // The blur layer sits on the device grid, so at blur 0 it matches the
        // plain contents (on a fractional place it resampled them, softening
        // the text the frame the field began to move); the contents keep
        // their exact place inside it.
        readonly property real dpr: Window.window ? Window.window.devicePixelRatio : 1
        // Rounded, not floored: the field settles on its place from either
        // side, and a floor flipped a device px there, jumping the text.
        x: Math.round(actions.shape.contentX * dpr) / dpr
        y: actions.deviceShiftY
        width: Math.ceil((actions.shape.field.x + actions.shape.field.width) * dpr) / dpr - x
        height: actions.size
        opacity: actions.fieldOpacity
        visible: opacity > 0
        layer.enabled: actions.morphing
        layer.effect: MultiEffect { blurEnabled: true; blurMax: 12; blur: 1 - actions.fieldOpacity }
        Item {
            // The contents hold still while the glass's end bounces.
            x: actions.shape.contentX - field.x
            y: -actions.deviceShiftY
            width: actions.shape.field.x + actions.shape.field.width - actions.shape.contentX; height: parent.height
            HeaderGlyph {
                kind: "search"
                width: 18; height: 18
                x: 14; y: (parent.height - height) / 2
                color: Qt.rgba(1, 1, 1, 0.6)
            }
            TextInput {
                id: input
                x: 39; width: parent.width - x - 36; height: parent.height
                verticalAlignment: TextInput.AlignVCenter
                clip: true
                color: Qt.rgba(1, 1, 1, 0.92)
                selectionColor: GridStyle.selectionColor
                selectedTextColor: GridStyle.selectedTextColor
                selectByMouse: true
                font.family: GridStyle.fontFamily
                font.pixelSize: 14
                font.weight: GridStyle.fontWeight
                font.variableAxes: GridStyle.fontVariableAxes
                font.features: GridStyle.fontFeatures
                renderType: Text.NativeRendering
                onTextChanged: actions.textEdited(text)
                onActiveFocusChanged: if (!activeFocus && !text) actions.searchOpen = false
                // Escape clears several marked items, then clears the text and
                // closes the field, closes an empty one, and only then dismisses
                // the Grid.
                Keys.onEscapePressed: {
                    if (actions.itemsMarked) actions.unmarkItems();
                    else if (text) actions.clearAndClose();
                    else if (actions.searchOpen) actions.returnFocus();
                    else actions.dismissed();
                }
                Keys.onDownPressed: actions.leave()
                Keys.onTabPressed: actions.leave()
                Keys.onBacktabPressed: actions.leave()
                Keys.onReturnPressed: actions.activate()
                Keys.onEnterPressed: actions.activate()
                Text {
                    anchors.fill: parent
                    verticalAlignment: Text.AlignVCenter
                    visible: !input.text
                    text: qsTr("Search")
                    color: Qt.rgba(1, 1, 1, 0.45)
                    font: input.font
                    renderType: Text.NativeRendering
                }
            }
            // Clear: appears with text, anchored to the field's right end.
            Item {
                width: 30; height: parent.height
                x: parent.width - width - 6
                opacity: input.text ? 1 : 0
                visible: opacity > 0
                Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutQuad } }
                HeaderGlyph {
                    kind: "clear"
                    width: 16; height: 16
                    anchors.centerIn: parent
                    color: clearArea.containsMouse ? Qt.rgba(1, 1, 1, 0.75) : Qt.rgba(1, 1, 1, 0.5)
                }
                MouseArea {
                    id: clearArea
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: { input.clear(); input.forceActiveFocus(); }
                }
            }
        }
    }
}
