import QtQuick

// Coverage is evaluated at this draw's target resolution. StackItem's accepted
// drop shadow wraps it in a layer, so that path samples the result on rotation.
ShaderEffect {
    required property var source
    required property size bodySize
    property real padding: 2
    property real cornerRadius: 7
    property real frameWidth: 2
    property color frameColor: Qt.rgba(1, 1, 1, 0.3)
    property bool filmstrip: false
    property real railWidth: 6
    width: bodySize.width + padding * 2
    height: bodySize.height + padding * 2
    fragmentShader: "qrc:/surfboard/stacks/thumbnail.frag.qsb"
}
