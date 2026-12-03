import QtQuick
import QtQuick.Shapes
import "lib/glass-lights.mjs" as Glass

// One glass traffic light (TrafficLights, the dock's Glass outline style):
// lib/glass-lights.mjs's stack of gradient-filled circles, drawn as vector
// shapes at the window's own scale, so the circle stays round and its rims
// crisp at a fractional scale (a rastered SVG resampled them). `hover` and
// `press` (0..1) ease the look over 150 ms, as the stylesheets' transition
// did, instead of swapping pictures.
Shape {
    id: light

    // 'red' | 'yellow' | 'green'; `muted` is the inactive window's glass
    property string hue: "red"
    property bool muted: false
    property real hover: 0
    property real press: 0
    property real dpr: 1

    readonly property real unit: width / 14
    readonly property var layers: muted ? Glass.mutedLayers(hover, press, width / 2 * dpr)
                                        : Glass.activeLayers(hue, hover, press, width / 2 * dpr)

    preferredRendererType: Shape.CurveRenderer

    component Layer: ShapePath {
        id: path
        required property int index
        readonly property var layer: light.layers[index] || null
        readonly property var stops: layer ? Glass.paddedStops(layer.stops) : []
        function stopColor(i) {
            const s = stops[i];
            return s ? Qt.rgba(s.color[0] / 255, s.color[1] / 255, s.color[2] / 255, s.alpha) : "transparent";
        }
        function stopAt(i) {
            return stops[i] ? stops[i].offset : 1;
        }
        strokeWidth: -1
        strokeColor: "transparent"
        fillColor: "transparent"
        fillGradient: !layer ? null : layer.kind === "linear" ? linear : radial
        property LinearGradient linear: LinearGradient {
            x1: 0; x2: 0
            y1: path.layer && path.layer.kind === "linear" ? path.layer.y1 * light.unit : 0
            y2: path.layer && path.layer.kind === "linear" ? path.layer.y2 * light.unit : 0
            GradientStop { position: path.stopAt(0); color: path.stopColor(0) }
            GradientStop { position: path.stopAt(1); color: path.stopColor(1) }
            GradientStop { position: path.stopAt(2); color: path.stopColor(2) }
            GradientStop { position: path.stopAt(3); color: path.stopColor(3) }
            GradientStop { position: path.stopAt(4); color: path.stopColor(4) }
            GradientStop { position: path.stopAt(5); color: path.stopColor(5) }
            GradientStop { position: path.stopAt(6); color: path.stopColor(6) }
            GradientStop { position: path.stopAt(7); color: path.stopColor(7) }
            GradientStop { position: path.stopAt(8); color: path.stopColor(8) }
        }
        property RadialGradient radial: RadialGradient {
            readonly property bool own: path.layer !== null && path.layer.kind === "radial"
            centerX: own ? path.layer.cx * light.unit : 0
            centerY: own ? path.layer.cy * light.unit : 0
            centerRadius: own ? path.layer.r * light.unit : 0
            focalX: centerX
            focalY: centerY
            focalRadius: 0
            GradientStop { position: path.stopAt(0); color: path.stopColor(0) }
            GradientStop { position: path.stopAt(1); color: path.stopColor(1) }
            GradientStop { position: path.stopAt(2); color: path.stopColor(2) }
            GradientStop { position: path.stopAt(3); color: path.stopColor(3) }
            GradientStop { position: path.stopAt(4); color: path.stopColor(4) }
            GradientStop { position: path.stopAt(5); color: path.stopColor(5) }
            GradientStop { position: path.stopAt(6); color: path.stopColor(6) }
            GradientStop { position: path.stopAt(7); color: path.stopColor(7) }
            GradientStop { position: path.stopAt(8); color: path.stopColor(8) }
        }
        PathAngleArc {
            centerX: light.width / 2
            centerY: light.height / 2
            radiusX: light.width / 2
            radiusY: light.height / 2
            startAngle: 0
            sweepAngle: 360
            moveToStart: true
        }
    }

    // the most layers a look has (the coloured lights' and the muted glass's)
    Layer { index: 0 }
    Layer { index: 1 }
    Layer { index: 2 }
    Layer { index: 3 }
    Layer { index: 4 }
}
