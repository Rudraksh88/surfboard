import QtQuick
import QtQuick.Shapes
import "controls"

// The window's close, zoom and minimize lights (kit: 15 px, 9 px gaps), in
// that order, as the user's decoration (ButtonsOnLeft=XAIF: close, maximize,
// minimize) and the window-preview popup (QuickLook's) have them; the
// colours keep their places (red, yellow, green), so the yellow light zooms
// and the green one minimizes (user, 2026-12-06).
// Hovering the cluster fades the macOS glyphs in on all three; a resize
// drops that, as the page did when WebKit's :hover stuck after a zoom.
// Each glyph is as big as its dot's content box, as the page's flexed SVGs
// shrank to (close: 2 px padding, minimize: none, zoom: 1 px). They are drawn
// as vector paths on the dot's exact centre: rastered SVGs sat half a device
// px left and a quarter low at 1.5 (WebKit's too, measured in the rig). The
// page's black at 50 % is drawn as that black over the dot, opaque: the
// close glyph's two strokes overlap, and Qt blends each one on its own.
// With the dock in the Glass outline style (`glass`) the dots are the
// KustomSierraBreeze decoration's glass, as Ghostty's and Obsidian's are
// (GlassLight, lib/glass-lights.mjs after scripts/glassgen.py): each eases
// lighter while the pointer is over it and darker while pressed, and an
// inactive window shows the muted white glass and white glyphs at 0.6, as
// Ghostty's, the two looks fading into each other with the window's focus.
// While the window is maximized (`restore`) the zoom glyph turns inward, as
// Obsidian's restore, a little larger than the outward one.
Row {
    id: lights

    property bool hovered: false
    property bool glass: false
    property bool restore: false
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
        // page's rotate-y-180 showed it. `fill` and `hue` (the glass's) go
        // by place, the rest by action.
        model: [
            { action: "close", tip: "Close", fill: "#ff605c", hue: "red", size: 11, box: 24, stroke: 4, round: true, crossing: true,
              path: "M6 18 18 6M6 6l12 12" },
            { action: "zoom", tip: "Zoom", fill: "#ffbd44", hue: "yellow", size: 13, box: 143, stroke: 0, round: false,
              // inward (Obsidian's restore glyph, mirrored as its glass snippet bakes it)
              restoreBox: 12, restoreSize: 14.5,
              restorePath: "M 2.82 5.18 L 5.18 2.82 A 0.48 0.48 0 0 1 6 3.16 L 6 5.52 C 6 5.79 5.78 6 5.52 6 L 3.16 6 A 0.48 0.48 0 0 1 2.82 5.18 Z M 9.18 6.82 L 6.82 9.18 A 0.48 0.48 0 0 1 6 8.84 L 6 6.48 A 0.48 0.48 0 0 1 6.48 6 L 8.84 6 A 0.48 0.48 0 0 1 9.18 6.82 Z",
              path: "M 34.758 32.8833 C 34.203 32.8817 33.753 33.3317 33.755 33.8862 L 33.908 87.5891 C 33.91 88.4786 34.986 88.9223 35.615 88.2933 L 89.1649 34.7432 C 89.7939 34.1142 89.3502 33.0387 88.4606 33.0361 L 34.758 32.8833 Z M 109.114 109.245 C 109.668 109.247 110.118 108.797 110.117 108.242 L 109.964 54.5394 C 109.961 53.6499 108.886 53.2061 108.257 53.8351 L 54.7067 107.385 C 54.0777 108.014 54.5214 109.09 55.4109 109.092 L 109.114 109.245 Z" },
            { action: "minimize", tip: "Minimize", fill: "#00ca4e", hue: "green", size: 15, box: 10, stroke: 1.5, round: false,
              path: "M2.3 5h5.4" },
        ]
        Item {
            id: light
            required property var modelData
            width: 15
            height: 15
            readonly property string hue: modelData.hue
            readonly property bool restoring: lights.restore && modelData.restorePath !== undefined
            readonly property real glyphBox: restoring ? modelData.restoreBox : modelData.box
            readonly property real glyphSize: restoring ? modelData.restoreSize : modelData.size
            // eased amounts, 150 ms linear as the stylesheets' transition
            property real hoverAmount: press.containsMouse ? 1 : 0
            property real pressAmount: press.pressed ? 1 : 0
            // the glass look of an inactive window
            property real unfocus: lights.glass && !Window.active ? 1 : 0
            Behavior on hoverAmount { NumberAnimation { duration: 150 } }
            Behavior on pressAmount { NumberAnimation { duration: 150 } }
            Behavior on unfocus { NumberAnimation { duration: 150 } }
            // the glyphs, shown while the cluster is hovered
            property real glyphs: lights.hovered ? 1 : 0
            Behavior on glyphs { NumberAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.cssEaseOut } }
            Rectangle {
                visible: !lights.glass
                anchors.fill: parent
                radius: 7.5
                color: light.modelData.fill
            }
            // focused and inactive glass, crossing over with the focus
            GlassLight {
                visible: lights.glass && opacity > 0
                opacity: 1 - light.unfocus
                anchors.fill: parent
                hue: light.hue
                hover: light.hoverAmount
                press: light.pressAmount
                dpr: light.Window.window ? light.Window.window.devicePixelRatio : 1
            }
            GlassLight {
                visible: lights.glass && opacity > 0
                opacity: light.unfocus
                anchors.fill: parent
                muted: true
                hover: light.hoverAmount
                press: light.pressAmount
                dpr: light.Window.window ? light.Window.window.devicePixelRatio : 1
            }
            // the glyph: dark on the coloured glass, and for an inactive
            // window white at 0.6. The close glyph's strokes cross, so it
            // fades as one layer, or the crossing adds up; the others draw
            // straight. The layer sits on this unscaled box, at the drawn
            // size: on the scaled path it rendered at the path's own box and
            // was scaled to the glyph (minimize's 10 px box drawn at 15 came
            // out soft at 1.5).
            Repeater {
                model: [
                    { ink: Qt.darker(light.modelData.fill, 2), inactive: false },
                    { ink: Qt.color("white"), inactive: true },
                ]
                Item {
                    id: glyph
                    required property var modelData
                    readonly property bool stroked: light.modelData.stroke > 0 && !light.restoring
                    x: (light.width - light.glyphSize) / 2
                    y: (light.height - light.glyphSize) / 2
                    width: light.glyphSize
                    height: light.glyphSize
                    visible: opacity > 0
                    opacity: modelData.inactive ? 0.6 * light.glyphs * light.unfocus : light.glyphs * (1 - light.unfocus)
                    layer.enabled: modelData.inactive && visible && light.modelData.crossing === true
                    layer.smooth: true
                    Shape {
                        width: light.glyphBox
                        height: light.glyphBox
                        scale: light.glyphSize / light.glyphBox
                        transformOrigin: Item.TopLeft
                        preferredRendererType: Shape.CurveRenderer
                        ShapePath {
                            strokeColor: glyph.stroked ? glyph.modelData.ink : "transparent"
                            strokeWidth: glyph.stroked ? light.modelData.stroke : -1
                            fillColor: glyph.stroked ? "transparent" : glyph.modelData.ink
                            capStyle: light.modelData.round ? ShapePath.RoundCap : ShapePath.FlatCap
                            joinStyle: light.modelData.round ? ShapePath.RoundJoin : ShapePath.MiterJoin
                            PathSvg { path: light.restoring ? light.modelData.restorePath : light.modelData.path }
                        }
                    }
                }
            }
            MouseArea {
                id: press
                anchors.fill: parent
                hoverEnabled: lights.glass
                onClicked: lights[light.modelData.action]()
                Tip { text: light.modelData.tip }
            }
        }
    }
}
