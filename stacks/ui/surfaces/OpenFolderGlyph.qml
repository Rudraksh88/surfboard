import QtQuick
import QtQuick.Shapes

// A fixed vector silhouette avoids font-dependent arrow glyphs and raster blur.
Item {
    property color color: "#30343b"
    id: root
    Shape {
        width: 40; height: 40
        anchors.centerIn: parent
        scale: Math.min(root.width, root.height) / 40
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: -1
            fillColor: root.color
            PathSvg {
                path: "M 23 5 Q 23 3 25 5 L 37 17 Q 39 19 37 21 L 25 33 Q 23 35 23 32 L 23 25 C 14 24 9 27 4 33 Q 2 35 3 31 C 5 18 11 13 23 13 Z"
            }
        }
    }
}
