import QtQuick
import QtQuick.Shapes
import "controls"

// The window's close, minimize and zoom lights (kit: 15 px, 9 px gaps).
// Hovering the cluster fades the macOS glyphs in on all three; a resize
// drops that, as the page did when WebKit's :hover stuck after a zoom.
// Each glyph is as big as its dot's content box, as the page's flexed SVGs
// shrank to (close: 2 px padding, minimize: none, zoom: 1 px). They are drawn
// as vector paths on the dot's exact centre: rastered SVGs sat half a device
// px left and a quarter low at 1.5 (WebKit's too, measured in the rig). The
// page's black at 50 % is drawn as that black over the dot, opaque: the
// close glyph's two strokes overlap, and Qt blends each one on its own.
Row {
    id: lights

    property bool hovered: false
    signal close()
    signal minimize()
    signal zoom()

    spacing: 9

    function unhover() {
        hovered = false;
    }

    HoverHandler {
        onHoveredChanged: lights.hovered = hovered
    }

    Repeater {
        // `box` is the glyph's SVG viewBox; zoom's path is mirrored, as the
        // page's rotate-y-180 showed it
        model: [
            { action: "close", tip: "Close", fill: "#ff605c", size: 11, box: 24, stroke: 4, round: true,
              path: "M6 18 18 6M6 6l12 12" },
            { action: "minimize", tip: "Minimize", fill: "#ffbd44", size: 15, box: 10, stroke: 1.5, round: false,
              path: "M2.3 5h5.4" },
            { action: "zoom", tip: "Zoom", fill: "#00ca4e", size: 13, box: 143, stroke: 0, round: false,
              path: "M 34.758 32.8833 C 34.203 32.8817 33.753 33.3317 33.755 33.8862 L 33.908 87.5891 C 33.91 88.4786 34.986 88.9223 35.615 88.2933 L 89.1649 34.7432 C 89.7939 34.1142 89.3502 33.0387 88.4606 33.0361 L 34.758 32.8833 Z M 109.114 109.245 C 109.668 109.247 110.118 108.797 110.117 108.242 L 109.964 54.5394 C 109.961 53.6499 108.886 53.2061 108.257 53.8351 L 54.7067 107.385 C 54.0777 108.014 54.5214 109.09 55.4109 109.092 L 109.114 109.245 Z" },
        ]
        Item {
            id: light
            required property var modelData
            width: 15
            height: 15
            Rectangle {
                anchors.fill: parent
                radius: 7.5
                color: light.modelData.fill
            }
            Shape {
                x: (light.width - light.modelData.size) / 2
                y: (light.height - light.modelData.size) / 2
                width: light.modelData.box
                height: light.modelData.box
                scale: light.modelData.size / light.modelData.box
                transformOrigin: Item.TopLeft
                preferredRendererType: Shape.CurveRenderer
                opacity: lights.hovered ? 1 : 0
                Behavior on opacity { NumberAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.cssEaseOut } }
                ShapePath {
                    readonly property color ink: Qt.darker(light.modelData.fill, 2)
                    strokeColor: light.modelData.stroke > 0 ? ink : "transparent"
                    strokeWidth: light.modelData.stroke > 0 ? light.modelData.stroke : -1
                    fillColor: light.modelData.stroke > 0 ? "transparent" : ink
                    capStyle: light.modelData.round ? ShapePath.RoundCap : ShapePath.FlatCap
                    joinStyle: light.modelData.round ? ShapePath.RoundJoin : ShapePath.MiterJoin
                    PathSvg { path: light.modelData.path }
                }
            }
            MouseArea {
                anchors.fill: parent
                onClicked: lights[light.modelData.action]()
                Tip { text: light.modelData.tip }
            }
        }
    }
}
