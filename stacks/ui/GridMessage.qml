import QtQuick
import QtQuick.Effects
import QtQuick.Shapes
import "surfaces"

// A message centred in the Grid, all in MacWhiteLabel's subdued vibrancy: a
// title at the folder name's weight and an optional detail line, under the
// user's exclamationmark.triangle glyph for a folder it cannot list
// ("Unavailable" and the reason); plain text for an empty folder or a search
// with no matches.
Column {
    id: root
    property bool warning: false
    property string title: ""
    property string detail: ""
    property real maximumWidth: 360
    spacing: 5

    Item {
        id: icon
        visible: root.warning
        // Glyph units to px. The item leaves half a unit round the glyph and
        // ten below it, its gap to the title (the effect layer clips to it).
        readonly property real unit: width / (glyph.width + 1)
        anchors.horizontalCenter: parent.horizontalCenter
        width: 36
        height: Math.round((glyph.height + 10) * unit)
        // The subdued label's colour and effect layer, as MacWhiteLabel does.
        layer.enabled: root.visible && visible
        layer.smooth: true
        layer.textureSize: Qt.size(width * 2.2, height * 2.2)
        layer.effect: MultiEffect { brightness: 10.0; contrast: 8.8; saturation: 0.0 }
        // exclamationmark.triangle.svg, flipped upright and cropped to the
        // glyph; filled only.
        Shape {
            id: glyph
            x: icon.unit / 2; y: icon.unit / 2
            width: 57.836; height: 52.508
            scale: icon.unit
            transformOrigin: Item.TopLeft
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                fillColor: "#08FFFFFF"
                strokeWidth: -1
                fillRule: ShapePath.WindingFill
                PathSvg {
                    path: "M 7.176 52.508 Q 4.941 52.508 3.33 51.562 Q 1.719 50.617 0.859 48.995 Q 0 47.373 0 "
                    + "45.396 Q 0 44.43 0.258 43.452 Q 0.516 42.475 1.074 41.551 L 22.795 3.566 Q 23.805 1.783 "
                    + "25.459 0.892 Q 27.113 0 28.918 0 Q 30.701 0 32.355 0.892 Q 34.01 1.783 35.041 3.566 L "
                    + "56.762 41.551 Q 57.299 42.475 57.567 43.452 Q 57.836 44.43 57.836 45.396 Q 57.836 47.373 "
                    + "56.966 48.995 Q 56.096 50.617 54.495 51.562 Q 52.895 52.508 50.639 52.508 Z M 7.219 "
                    + "48.791 L 50.574 48.791 Q 52.186 48.791 53.088 47.76 Q 53.99 46.729 53.99 45.375 Q 53.99 "
                    + "44.344 53.453 43.334 L 31.754 5.371 Q 31.281 4.512 30.508 4.146 Q 29.734 3.781 28.918 "
                    + "3.781 Q 28.102 3.781 27.317 4.146 Q 26.533 4.512 26.039 5.371 L 4.361 43.312 Q 4.082 "
                    + "43.828 3.953 44.354 Q 3.824 44.881 3.824 45.375 Q 3.824 46.729 4.727 47.76 Q 5.629 "
                    + "48.791 7.219 48.791 Z M 28.896 33.988 Q 27.027 33.988 27.006 32.033 L 26.662 17.252 Q "
                    + "26.662 16.328 27.274 15.716 Q 27.887 15.104 28.875 15.104 Q 29.842 15.104 30.476 15.727 "
                    + "Q 31.109 16.35 31.088 17.273 L 30.744 32.033 Q 30.701 33.988 28.896 33.988 Z M 28.896 "
                    + "42.732 Q 27.801 42.732 26.984 41.948 Q 26.168 41.164 26.168 40.09 Q 26.168 38.994 26.974 "
                    + "38.221 Q 27.779 37.447 28.896 37.447 Q 30.014 37.447 30.819 38.21 Q 31.625 38.973 31.625 "
                    + "40.09 Q 31.625 41.186 30.809 41.959 Q 29.992 42.732 28.896 42.732 Z"
                }
            }
        }
    }
    MacWhiteLabel {
        anchors.horizontalCenter: parent.horizontalCenter
        variant: "sub"
        weight: mainWeight
        font.pixelSize: 15
        text: root.title
    }
    MacWhiteLabel {
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(implicitWidth, root.maximumWidth)
        variant: "sub"
        font.pixelSize: 14
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        visible: text.length > 0
        text: root.detail
    }
}
