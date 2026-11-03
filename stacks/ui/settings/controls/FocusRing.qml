import QtQuick
import ".."

// The keyboard focus ring, the page's `:focus-visible` box-shadow
// `0 0 0 3px var(--accent-soft)`: a hard halo outside a rounded box (3.5 px
// around switches and slider knobs), shown while `focused` and the last
// input was a key (KeyFocus). Place it like a BoxShadow: `box` in its parent;
// `color` replaces the accent where the page's would not read (presets).
// The shadow is made only while shown: one ring shows at a time, and a page's
// hundred idle ShaderEffects cost 3-4 MiB (rig A/B, 2026-11-03).
Item {
    id: ring

    property rect box: Qt.rect(0, 0, 0, 0)
    property real radius: 0
    property real spread: 3
    property color color: Style.accentSoft
    property bool focused: false
    readonly property bool shown: focused && KeyFocus.visible

    visible: shown

    Loader {
        active: ring.shown
        sourceComponent: BoxShadow {
            box: ring.box
            radius: ring.radius
            spread: ring.spread
            color: ring.color
        }
    }
}
