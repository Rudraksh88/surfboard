import QtQuick
import QtQuick.Shapes

// Vector glyphs for the Grid header's pill, drawn in a 20 px box and scaled:
// an outlined folder and a magnifier after the mockup, and the user's clear
// icon (reference clear.svg, 16 px viewBox; its even-odd path cuts the cross
// out of the disc). Part of the native module: Settings' search field draws
// the same magnifier and clear button.
Item {
    id: glyph
    property string kind: "folder"
    property color color: Qt.rgba(1, 1, 1, 0.92)
    property real strokeWidth: 1.5
    implicitWidth: 20
    implicitHeight: 20
    Shape {
        width: 20; height: 20
        anchors.centerIn: parent
        scale: Math.min(glyph.width, glyph.height) / 20
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: glyph.kind === "clear" ? "transparent" : glyph.color
            strokeWidth: glyph.kind === "clear" ? -1 : glyph.strokeWidth * 20 / Math.max(1, Math.min(glyph.width, glyph.height))
            fillColor: glyph.kind === "clear" ? glyph.color : "transparent"
            fillRule: ShapePath.OddEvenFill
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg {
                path: glyph.kind === "search"
                    ? "M 3 8.6 A 5.6 5.6 0 1 1 14.2 8.6 A 5.6 5.6 0 1 1 3 8.6 Z M 12.6 12.6 L 17 17"
                    : glyph.kind === "clear"
                    // clear.svg scaled from its 16 px viewBox to 20 px.
                    ? "M 10 1.3135 C 5.202 1.3135 1.3135 5.202 1.3135 10 C 1.3135 14.798 5.202 18.6865 10 18.6865 "
                      + "C 14.798 18.6865 18.6865 14.798 18.6865 10 C 18.6865 5.202 14.798 1.3135 10 1.3135 Z "
                      + "M 7.3511 5.9375 L 10 8.5548 L 12.6489 5.9375 L 14.0941 7.3975 L 11.4623 10 L 14.0941 12.6001 "
                      + "L 12.6489 14.0625 L 10 11.4429 L 7.3486 14.0625 L 5.9058 12.6001 L 8.5377 10 L 5.9058 7.3975 Z"
                    : "M 2.8 6.2 Q 2.8 4.4 4.6 4.4 L 7.9 4.4 Q 8.7 4.4 9.2 5 L 10.1 6.1 L 15.4 6.1 "
                      + "Q 17.2 6.1 17.2 7.9 L 17.2 14.3 Q 17.2 16.1 15.4 16.1 L 4.6 16.1 Q 2.8 16.1 2.8 14.3 Z "
                      + "M 2.8 8.6 L 17.2 8.6"
            }
        }
    }
}
