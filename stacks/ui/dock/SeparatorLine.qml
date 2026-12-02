// A separator's line (DockTile, and DragFollower's lifted copy): 2 px wide,
// vibrant light as bright as white at 0.22 over the reference plate
// (lib/vibrancy.mjs). `lit` (0..1) lights it, while its dock menu is open or
// it is dragged: the line goes to the active dot's white and takes the dot's
// glow along its length (DockGlow as a capsule). Over a light backdrop
// (`darkness` from a BackdropMark) the line turns plus-darker instead, darker
// when lit, and the glow goes, as the active dot's does.
import QtQuick
// VibrantRect.
import Surfboard.Stacks.Native
import "lib/vibrancy.mjs" as Vibrancy

Item {
    id: line
    property real lit: 0
    property real darkness: 0
    // The probed luma behind the line (plusDarkerAlpha's backdrop); -1 unknown.
    property real backdrop: -1
    width: 2

    // Under the line, as the dot's glow is under the dot.
    DockGlow {
        anchors.centerIn: parent
        visible: opacity > 0
        opacity: line.lit * (1 - line.darkness)
        dotRadius: line.width / 2
        halfLength: Math.max(0, line.height / 2 - line.width / 2)
        blur: 12
        spread: 4
        // Two thirds of the dot's 0.45: the capsule's coverage at its middle
        // is 0.60 against 0.29 at the dot's centre, so its peak still adds
        // 1.35 times the dot's light (0.18 against 0.13).
        strength: 0.3
    }
    VibrantRect {
        rectWidth: line.width
        rectHeight: line.height
        cornerRadius: line.width / 2
        lift: Vibrancy.separatorLift(line.lit)
        darkness: line.darkness
        darkAlpha: Vibrancy.plusDarkerAlpha(lift, line.backdrop)
    }
}
