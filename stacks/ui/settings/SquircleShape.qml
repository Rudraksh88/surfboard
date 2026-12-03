import QtQuick
import QtQuick.Shapes
import "lib/squircle.mjs" as Squircle

// The window's squircle (lib/squircle.mjs), filled or stroked: the shell's
// fill, the sidebar's and the pane's halves, and the outline rings. A stroke
// lies wholly inside the box, as a Rectangle's border does.
Shape {
    id: shape

    property real radius: 0
    // the corner's handle reach (the dock plate's k)
    property real k: 0.8
    property bool topLeft: true
    property bool topRight: true
    property bool bottomRight: true
    property bool bottomLeft: true
    property color fillColor: "transparent"
    property color strokeColor: "transparent"
    property real strokeWidth: 0

    preferredRendererType: Shape.CurveRenderer

    ShapePath {
        fillColor: shape.fillColor
        strokeColor: shape.strokeWidth > 0 ? shape.strokeColor : "transparent"
        strokeWidth: shape.strokeWidth > 0 ? shape.strokeWidth : -1
        joinStyle: ShapePath.MiterJoin
        PathSvg {
            path: Squircle.squirclePath(shape.width, shape.height, {
                tl: shape.topLeft ? shape.radius : 0,
                tr: shape.topRight ? shape.radius : 0,
                br: shape.bottomRight ? shape.radius : 0,
                bl: shape.bottomLeft ? shape.radius : 0,
            }, shape.k, shape.strokeWidth / 2)
        }
    }
}
