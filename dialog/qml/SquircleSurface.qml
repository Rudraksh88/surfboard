import QtQuick
import QtQuick.Effects
import QtQuick.Shapes
import "SquircleGeometry.js" as Squircle

Item {
    id: root

    property real radius: 32
    property real handleFactor: 0.757
    property color fillColor: Qt.rgba(0, 0, 0, 0.48)
    property color outlineColor: Qt.rgba(0, 0, 0, 0.5)
    property color rimColor: Qt.rgba(1, 1, 1, 0.2)
    property real shadowMargin: 112
    property real shadowBlurMax: 84
    property real shadowOpacity: 1.0
    property real shadowOffsetY: 16
    property real shadowSpread: 1.1
    property bool rimAdditive: true
    property real rimIntensity: 1.0

    Shape {
        id: silhouette
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer

        layer.enabled: true
        layer.effect: MultiEffect {
            autoPaddingEnabled: false
            paddingRect: Qt.rect(root.shadowMargin, root.shadowMargin,
                                 root.shadowMargin, root.shadowMargin)
            shadowEnabled: true
            shadowColor: Qt.rgba(0, 0, 0, root.shadowOpacity)
            blurMax: root.shadowBlurMax
            shadowBlur: 1.0
            shadowScale: root.shadowSpread
            shadowVerticalOffset: root.shadowOffsetY
        }

        ShapePath {
            fillColor: root.fillColor
            strokeColor: "transparent"
            strokeWidth: 0
            joinStyle: ShapePath.RoundJoin
            capStyle: ShapePath.RoundCap
            PathSvg {
                path: Squircle.svgPath(silhouette.width, silhouette.height,
                                       root.radius, root.handleFactor, 0)
            }
        }
    }

    // The one-pixel contour bypasses the shadow texture, keeping it direct and
    // unresampled at fractional output scales.
    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        z: 1

        ShapePath {
            fillColor: "transparent"
            strokeColor: root.outlineColor
            strokeWidth: 1
            joinStyle: ShapePath.RoundJoin
            capStyle: ShapePath.RoundCap
            PathSvg {
                path: Squircle.svgPath(silhouette.width, silhouette.height,
                                       root.radius, root.handleFactor, 0)
            }
        }
    }

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        z: 1
        layer.enabled: root.rimAdditive
        layer.samples: 4
        layer.effect: ShaderEffect {
            property variant source
            property real intensity: root.rimIntensity
            // Pinned to the resource, not resolved beside this file: the compiled
            // .qsb only exists in the binary, and the card can be loaded from the
            // source tree (SURFBOARD_DIALOG_QML_DIR).
            fragmentShader: "qrc:/qml/shaders/additive.frag.qsb"
        }

        ShapePath {
            fillColor: "transparent"
            strokeColor: root.rimColor
            strokeWidth: 1
            joinStyle: ShapePath.RoundJoin
            capStyle: ShapePath.RoundCap
            PathSvg {
                path: Squircle.svgPath(silhouette.width, silhouette.height,
                                       root.radius, root.handleFactor, 1)
            }
        }
    }
}
