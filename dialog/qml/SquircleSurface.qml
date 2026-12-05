import QtQuick
import QtQuick.Effects
import QtQuick.Shapes
import "SquircleGeometry.js" as Squircle

Item {
    id: root

    property real radius: 32
    property real handleFactor: 0.757
    property color fillColor: Qt.rgba(0.1, 0.1, 0.1, 0.48)
    // The outline at the card's sides. Across the top and bottom it eases to
    // outlineCenterStrength of that, as the Grid panel's dark ring does
    // (tooltippaint.cpp paintPlusDarkerOuterRing, plate rules): full opacity
    // within radius × outlineCornerReach + 1 px of each side. A centre
    // strength of 1 is the flat outline.
    // Near black, not black: Better Blur DX reads this window's alpha
    // shadow-keyed (kind alpha-keyed, src/plate_blur.rs), where pure black is
    // shadow and gets no blur. A black outline left the backdrop sharp under
    // its outer half, specks of bright backdrop along the rim. At 0.08 its
    // faintest stretch (top and bottom middle) still keys as glass.
    property color outlineColor: Qt.rgba(0.08, 0.08, 0.08, 0.5)
    property real outlineCenterStrength: 0.45
    property real outlineCornerReach: 0.3
    property color rimColor: Qt.rgba(1, 1, 1, 0.2)
    property real shadowMargin: 112
    property real shadowBlurMax: 84
    property real shadowOpacity: 1.0
    property real shadowOffsetY: 16
    property real shadowSpread: 1.1
    property bool rimAdditive: true
    property real rimIntensity: 1.0
    // The bell light (shaders/bellrim.frag) instead of the flat rimColor line:
    // rim and glow depth in logical px from the outline's inner edge, and
    // their strength on a fully lit row mid-edge. rimIntensity scales both.
    property bool bellRim: true
    property real rimDepth: 1.0
    property real rimLight: 0.328
    property real glowDepth: 30.7
    property real glowLight: 0.04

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
        id: outline
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        z: 1

        // Where the side opacity has eased to the centre's, as a fraction of
        // the width (clamped as the Grid's plate rules clamp it).
        readonly property real sideStop: Math.max(0.005, Math.min(0.25,
            (root.radius * root.outlineCornerReach + 1) / Math.max(width, 1)))
        readonly property color centerColor: Qt.rgba(root.outlineColor.r, root.outlineColor.g,
                                                     root.outlineColor.b,
                                                     root.outlineColor.a * root.outlineCenterStrength)

        ShapePath {
            fillColor: "transparent"
            strokeWidth: 1
            strokeGradient: LinearGradient {
                x1: 0; y1: 0; x2: outline.width; y2: 0
                GradientStop { position: 0; color: root.outlineColor }
                GradientStop { position: outline.sideStop; color: outline.centerColor }
                GradientStop { position: 1 - outline.sideStop; color: outline.centerColor }
                GradientStop { position: 1; color: root.outlineColor }
            }
            joinStyle: ShapePath.RoundJoin
            capStyle: ShapePath.RoundCap
            PathSvg {
                path: Squircle.svgPath(silhouette.width, silhouette.height,
                                       root.radius, root.handleFactor, 0)
            }
        }
    }

    // The Grid panel's glass edge (stacks/native/tooltippaint.cpp
    // paintBellLight), per fragment: the top and bottom light swells to
    // mid-edge in a bell, a rim runs down the sides fading out at mid-height,
    // the glow under it falls off exponentially, all dithered and added
    // plus-lighter inside the outline's inner edge.
    ShaderEffect {
        anchors.fill: parent
        z: 1
        visible: root.bellRim
        readonly property size itemSize: Qt.size(width, height)
        readonly property real cornerRadius: root.radius
        readonly property real handleFactor: root.handleFactor
        // The 1 px outline is centred on the outline, so its inner edge is
        // half a pixel in.
        readonly property real innerEdge: 0.5
        readonly property real rimDepth: root.rimDepth
        readonly property real rimLight: root.rimLight * root.rimIntensity
        readonly property real glowDepth: root.glowDepth
        readonly property real glowLight: root.glowLight * root.rimIntensity
        readonly property real additive: root.rimAdditive ? 1 : 0
        // Pinned to the resource, as additive.frag below.
        fragmentShader: "qrc:/qml/shaders/bellrim.frag.qsb"
    }

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        z: 1
        visible: !root.bellRim
        layer.enabled: root.rimAdditive && !root.bellRim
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
