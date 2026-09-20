import QtQuick
import QtQuick.Shapes
import "Geometry.js" as Geometry

Item {
    id: root
    property real radius: 16
    property real cornerRatio: 0.8
    property real inset: 1
    property real arrowHeight: 0
    property real arrowHalfWidth: 6.3
    property real arrowShoulder: 4
    property real arrowTipRadius: 1.6
    property real arrowX: width / 2
    property color fillColor: Qt.rgba(0.02, 0.02, 0.02, 0.5)
    property color outlineColor: Qt.rgba(0.04, 0.04, 0.04, 0.8)
    property color highlightColor: "white"
    property real highlightStrength: 0.24
    property real specularStrength: 0.38
    property real outlineWidth: 1
    readonly property string path: Geometry.outline(width, height, radius, cornerRatio,
        inset, arrowHeight, arrowHalfWidth, arrowShoulder, arrowTipRadius, arrowX)

    // Vector geometry stays fixed during open/close transforms. Soft shadows must
    // not be painted into this alpha-blurred surface; see stacks-plan.md.
    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: root.outlineColor
            strokeWidth: root.outlineWidth
            fillColor: root.fillColor
            PathSvg { path: root.path }
        }
        ShapePath {
            strokeColor: Qt.rgba(root.highlightColor.r, root.highlightColor.g,
                root.highlightColor.b, root.specularStrength)
            strokeWidth: 0.6
            fillGradient: LinearGradient {
                x1: 0; y1: 0; x2: 0; y2: root.height
                GradientStop { position: 0; color: Qt.rgba(root.highlightColor.r,
                    root.highlightColor.g, root.highlightColor.b, root.highlightStrength) }
                GradientStop { position: 0.5; color: "transparent" }
                GradientStop { position: 1; color: Qt.rgba(1, 1, 1, root.highlightStrength * 0.2) }
            }
            PathSvg { path: root.path }
        }
    }
}
