// The active dot's glow, a CSS box-shadow in white: a disk of the dot's
// radius plus `spread`, blurred by a Gaussian of sigma = blur / 2, evaluated
// exactly per device pixel (dockglow.frag). It replaces a RectangularShadow
// whose approximation streaked along the axes (15-25 % brighter there than on
// the diagonals). Centre it on the dot. It adds light instead of painting
// over (alpha 0), so the icon glass blur, which follows the dock's alpha,
// leaves it alone. `halfLength` stretches the dot into an upright capsule of
// that straight half length: a lit separator's line (DockTile, DragFollower).
import QtQuick
// Loads the native library that carries the shader resources.
import Surfboard.Stacks.Native

ShaderEffect {
    property real dotRadius: 3
    property real spread: 4
    property real blur: 16
    property color color: "white"
    // Light added at full coverage. The RectangularShadow painted white at
    // 0.6 (1.07 times this shape's coverage, fitted), which adds
    // 0.64 * (1 - backdrop); 0.45 matches that over a plate 30 % bright.
    property real strength: 0.45
    property real halfLength: 0
    readonly property real diskRadius: dotRadius + spread
    readonly property real sigma: blur / 2
    // Out to 3.5 sigma past the disk, where the glow is under 0.1 of a level.
    readonly property real reach: Math.ceil(diskRadius + 3.5 * sigma)
    width: 2 * reach
    height: 2 * (reach + halfLength)
    fragmentShader: "qrc:/surfboard/stacks/dockglow.frag.qsb"
}
