import QtQuick
import Surfboard.Stacks.Native
import "controls"
import "lib/scroll-fx.mjs" as Fx
import "lib/keyboard.mjs" as Kb
import "lib/search-target.mjs" as Target

// The content side (SettingsApp.svelte .content): the section title, the
// section's scroll column with its edge fades, and the overlay scrollbar.
// `section` is the current section's component. The column scrolls as the
// Grid does (MomentumFlickable: touchpad momentum, eased wheel notches, rubber
// bands at both ends); keys glide it (keyboard.mjs), and a control that takes
// keyboard focus is glided clear of the fades.
Item {
    id: pane

    property string title
    property Component section
    property bool connected: false
    // the window's corner radius (0 while maximized) and squircle k
    property real radius: Style.windowRadius
    property real cornerK: 0.8
    readonly property alias flickable: scroller
    readonly property Item page: loader.item

    // padding 0 28 24; the column is at most 580 wide, centred
    readonly property real inner: width - 56
    readonly property real columnWidth: Math.min(Style.columnMax, inner)
    readonly property real columnX: 28 + (inner - columnWidth) / 2

    function resetScroll() {
        scroller.scrollTo(0);
    }
    function scrollTo(target) {
        scroller.glideTo(target);
    }
    readonly property real maxScroll: scroller.bounds.hi
    // Up/Down, Page Up/Down, Home/End and Space that the focused control left
    // alone; none while a menu or the picker is open, which scrolling closes
    function scrollKey(event) {
        if (!connected || Overlays.open) return;
        const target = Kb.scrollTarget(KeyFocus.action(event), scroller.goal(), scroller.height, maxScroll);
        if (target === null) return;
        event.accepted = true;
        scrollTo(target);
    }
    // the ring's 3.5 px stays inside too
    function reveal(item) {
        if (!loader.item || !KeyFocus.within(item, loader.item)) return;
        const r = item.mapToItem(scroller.contentItem, 0, 0, item.width, item.height);
        const target = Kb.revealTarget(r.y - 4, r.y + r.height + 4, scroller.goal(),
                                       scroller.height, maxScroll, Fx.FADE_RANGE);
        if (target !== null) scrollTo(target);
    }
    Connections {
        target: KeyFocus
        function onArrived(item) { pane.reveal(item); }
    }

    // A search result (a settings-index.mjs entry), shown once its page is
    // made: its row (or, hidden, the row that would show it; or its group's
    // card) glides into view and flashes. A section opens at its top.
    property var pendingEntry: null
    function showEntry(entry) {
        pendingEntry = entry;
        flashing.stop();
        flash.strength = 0;
        Qt.callLater(pane.showPending);
    }
    // Positioners lay out at the next polish; the jump needs their places
    // now, inner columns first.
    function settle(item) {
        for (const child of item.children) settle(child);
        if (typeof item.forceLayout === "function") item.forceLayout();
    }
    function showPending() {
        const entry = pendingEntry;
        pendingEntry = null;
        if (!entry || !loader.item) return;
        settle(loader.item);
        const found = Target.findTarget(loader.item, entry);
        if (!found) return;
        const item = found.item;
        const r = item.mapToItem(scroller.contentItem, 0, 0, item.width, item.height);
        // a row: inside the card's 1 px border; the card: its own corners
        const row = found.kind !== "group";
        flash.x = r.x + (row ? 3 : 0);
        flash.y = r.y + (row ? 3 : 0);
        flash.width = r.width - (row ? 6 : 0);
        flash.height = r.height - (row ? 6 : 0);
        flash.radius = row ? 8 : 12;
        // shown clear of the fades already: stay; else a third of the way down
        const clear = r.y - Fx.FADE_RANGE >= scroller.goal() && r.y + r.height + Fx.FADE_RANGE <= scroller.goal() + scroller.height;
        if (!clear)
            scrollTo(Math.max(0, Math.min(maxScroll, r.y - Math.max(Fx.FADE_RANGE, (scroller.height - r.height) / 3))));
        flashing.restart();
    }
    Connections {
        target: Overlays
        function onOpening(anchor, keyboard) {
            if (!loader.item || !KeyFocus.within(anchor, loader.item) || !scroller.moving) return;
            // Keyboard opens finish the reveal before placement. A pointer
            // open stops the scroll in place, keeping the anchor under it.
            if (keyboard) scroller.scrollTo(Math.max(0, Math.min(pane.maxScroll, scroller.goal())));
            else scroller.stop();
        }
    }

    SquircleShape {
        anchors.fill: parent
        radius: pane.radius
        k: pane.cornerK
        topLeft: false
        bottomLeft: false
        fillColor: Qt.rgba(0, 0, 0, 0.5)
    }

    UiText {
        x: pane.columnX + 5
        y: (Style.topbarHeight - 17) / 2
        width: pane.columnWidth - 19
        lineBox: 17
        text: pane.title
        font.family: Style.fontDisplay
        font.pixelSize: 17
        font.weight: Font.DemiBold
        font.letterSpacing: -0.1
    }

    UiText {
        visible: !pane.connected
        x: 28
        y: Style.topbarHeight
        width: pane.inner
        height: pane.height - 24 - Style.topbarHeight
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        text: "Waiting for the dock host…"
        color: Style.inkLo
        font.family: Style.fontMono
        font.pixelSize: 11
        font.weight: Font.DemiBold
        font.letterSpacing: 0.33
        font.features: { "zero": 1 }
    }

    // the scroller: 6 px into the topbar, to the content's bottom padding
    Item {
        id: column
        visible: pane.connected
        x: pane.columnX
        y: Style.topbarHeight - 6
        width: pane.columnWidth
        height: pane.height - 24 - Style.topbarHeight

        readonly property var fade: Fx.fades(scroller.contentY, scroller.contentHeight, scroller.height)

        Keys.onPressed: event => pane.scrollKey(event)

        layer.enabled: fade.top > 0 || fade.bottom > 0
        layer.effect: ShaderEffect {
            readonly property size itemSize: Qt.size(width, height)
            readonly property real radius: 0
            readonly property real fadeTop: Fx.FADE_RANGE * column.fade.top
            readonly property real fadeBottom: Fx.FADE_RANGE * column.fade.bottom
            fragmentShader: "qrc:/surfboard/stacks/clipfade.frag.qsb"
        }

        MomentumFlickable {
            id: scroller
            anchors.fill: parent
            clip: true
            // Ctrl+wheel stays inert, as it was for WebKit's zoom.
            controlScrolls: false
            contentWidth: width
            // padding 0 14 20 2
            contentHeight: loader.height + 20

            Loader {
                id: loader
                x: 2
                width: scroller.width - 16
                active: pane.connected
                sourceComponent: pane.section
                onLoaded: {
                    flashing.stop();
                    flash.strength = 0;
                    pane.resetScroll();
                }
            }

            // The search's flash over the row it found: an accent wash with
            // its edge, twice.
            Box {
                id: flash
                property real strength: 0
                visible: strength > 0
                color: Qt.rgba(Style.accent.r, Style.accent.g, Style.accent.b, 0.16 * strength)
                borderWidth: 1
                borderColor: Qt.rgba(Style.accent.r, Style.accent.g, Style.accent.b, 0.6 * strength)
                SequentialAnimation {
                    id: flashing
                    NumberAnimation { target: flash; property: "strength"; to: 1; duration: 150; easing.type: Easing.OutQuad }
                    PauseAnimation { duration: 350 }
                    NumberAnimation { target: flash; property: "strength"; to: 0.3; duration: 250; easing.type: Easing.InOutQuad }
                    NumberAnimation { target: flash; property: "strength"; to: 1; duration: 200; easing.type: Easing.InOutQuad }
                    PauseAnimation { duration: 500 }
                    NumberAnimation { target: flash; property: "strength"; to: 0; duration: 600; easing.type: Easing.InOutQuad }
                }
            }

            onContentYChanged: Overlays.dismiss()
        }
    }

    OverlayScrollbar {
        x: pane.width - 4 - width
        y: column.y + 2
        flickable: scroller
    }
}
