import QtQuick

// One CSS box-shadow layer of a rounded box (stacks/native/boxshadow.frag):
// place it in the box's parent and set `box` to the box's rect there. Outer
// shadows paint only outside the box, inset ones only inside, as CSS does.
ShaderEffect {
    id: shadow

    property rect box: Qt.rect(0, 0, 0, 0)
    property real radius: 0
    property real offsetX: 0
    property real offsetY: 0
    property real blur: 0
    property real spread: 0
    property bool insetShadow: false
    property color color: "black"

    // Gaussian tails fade out by 3 sigma = 1.5 blur.
    readonly property real reach: insetShadow ? 0
        : Math.ceil(blur * 1.5 + Math.max(0, spread) + Math.max(Math.abs(offsetX), Math.abs(offsetY))) + 1

    x: box.x - reach
    y: box.y - reach
    width: box.width + 2 * reach
    height: box.height + 2 * reach

    readonly property size itemSize: Qt.size(width, height)
    readonly property rect area: Qt.rect(reach, reach, box.width, box.height)
    readonly property point offset: Qt.point(offsetX, offsetY)
    readonly property real inset: insetShadow ? 1 : 0
    fragmentShader: "qrc:/surfboard/stacks/boxshadow.frag.qsb"
}
