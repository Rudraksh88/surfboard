import QtQuick
import "lib/vibrancy.mjs" as Vibrancy

// Whether a vibrant mark (a running dot, the separator) shows light or
// plus-darker (docs/adaptive-dots.md): the backdrop probe's luma at the
// parent's centre x, with a gap against flicker (lib/vibrancy.mjs). Read only
// when a reading arrives or the mark appears; nothing runs per frame. No
// probe, or no reading yet: light, as before. The backdrop it keeps (for the
// dark look's alpha) changes only while dark and by a visible step, so a
// light mark never redraws for a reading.
Item {
    id: mark
    property var probe: null
    property bool dark: false
    // The probed luma behind the mark (plusDarkerAlpha's backdrop); -1 unknown.
    property real backdrop: -1
    property real darkness: dark ? 1 : 0
    Behavior on darkness { NumberAnimation { duration: 200; easing.type: Easing.InOutQuad } }

    function sample() {
        if (!probe || !probe.reading || !parent) {
            dark = false;
            return;
        }
        const b = probe.lumaAt(parent.mapToItem(null, parent.width / 2, 0).x);
        dark = Vibrancy.nextDark(dark, b);
        backdrop = Vibrancy.nextBackdrop(dark, backdrop, b);
    }

    Connections {
        target: mark.probe
        function onLumaChanged() { mark.sample(); }
    }
    Component.onCompleted: sample()
}
