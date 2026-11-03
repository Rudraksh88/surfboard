import QtQuick
import "controls"
import "lib/scroll-fx.mjs" as Fx
import "lib/keyboard.mjs" as Kb

// The content side (SettingsApp.svelte .content): the section title, the
// section's scroll column with its edge fades and lerped wheel (scroll-fx.js),
// and the overlay scrollbar. `section` is the current section's component.
// Keys scroll the column through the same lerp (keyboard.mjs), and a control
// that takes keyboard focus is scrolled clear of the fades.
Item {
    id: pane

    property string title
    property Component section
    property bool connected: false
    readonly property alias flickable: scroller
    readonly property Item page: loader.item

    // padding 0 28 24; the column is at most 580 wide, centred
    readonly property real inner: width - 56
    readonly property real columnWidth: Math.min(Style.columnMax, inner)
    readonly property real columnX: 28 + (inner - columnWidth) / 2

    function resetScroll() {
        lerp.running = false;
        scroller.contentY = 0;
    }
    function scrollTo(target) {
        lerp.goal = target;
        lerp.running = true;
    }
    readonly property real maxScroll: Math.max(0, scroller.contentHeight - scroller.height)
    // Up/Down, Page Up/Down, Home/End and Space that the focused control left
    // alone; none while a menu or the picker is open, which scrolling closes
    function scrollKey(event) {
        if (!connected || Overlays.open) return;
        const target = Kb.scrollTarget(KeyFocus.action(event), lerp.running ? lerp.goal : scroller.contentY,
                                       scroller.height, maxScroll);
        if (target === null) return;
        event.accepted = true;
        scrollTo(target);
    }
    // the ring's 3.5 px stays inside too
    function reveal(item) {
        if (!loader.item || !KeyFocus.within(item, loader.item)) return;
        const r = item.mapToItem(scroller.contentItem, 0, 0, item.width, item.height);
        const target = Kb.revealTarget(r.y - 4, r.y + r.height + 4, lerp.running ? lerp.goal : scroller.contentY,
                                       scroller.height, maxScroll, Fx.FADE_RANGE);
        if (target !== null) scrollTo(target);
    }
    Connections {
        target: KeyFocus
        function onArrived(item) { pane.reveal(item); }
    }
    Connections {
        target: Overlays
        function onOpening(anchor, keyboard) {
            if (!loader.item || !KeyFocus.within(anchor, loader.item) || !lerp.running) return;
            // Keyboard opens finish the reveal before placement. A pointer
            // open stops a wheel glide in place, keeping the anchor under it.
            lerp.running = false;
            if (keyboard) scroller.contentY = Math.max(0, Math.min(pane.maxScroll, lerp.goal));
        }
    }

    Rectangle {
        anchors.fill: parent
        topRightRadius: Style.windowRadius
        bottomRightRadius: Style.windowRadius
        color: Qt.rgba(0, 0, 0, 0.5)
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

        Flickable {
            id: scroller
            anchors.fill: parent
            interactive: false
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            contentWidth: width
            // padding 0 14 20 2
            contentHeight: loader.height + 20

            Loader {
                id: loader
                x: 2
                width: scroller.width - 16
                active: pane.connected
                sourceComponent: pane.section
                onLoaded: pane.resetScroll()
            }

            onContentYChanged: Overlays.dismiss()
        }

        // lerped wheel (scroll-fx.js): each event moves a target, every frame
        // closes 16 % of the gap
        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            onWheel: event => {
                if (event.modifiers & Qt.ControlModifier) return;
                const max = Math.max(0, scroller.contentHeight - scroller.height);
                if (!lerp.running) lerp.goal = scroller.contentY;
                lerp.goal = Fx.wheelTarget(lerp.goal, event.pixelDelta.y, event.angleDelta.y, max);
                lerp.running = true;
            }
        }
        FrameAnimation {
            id: lerp
            property real goal: 0
            onTriggered: {
                const next = Fx.lerpStep(scroller.contentY, goal);
                scroller.contentY = next.value;
                if (next.done) running = false;
            }
        }
    }

    OverlayScrollbar {
        x: pane.width - 4 - width
        y: column.y + 2
        flickable: scroller
    }
}
