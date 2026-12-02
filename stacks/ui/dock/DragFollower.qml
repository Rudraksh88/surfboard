// The tile being dragged (docs/qml-dock-parity.md section 15b): its icon (or
// letter, or a separator's line, lit while lifted) centred on the drag point,
// lifted to 1.25 and springing into place with the commit's stretch and skew. While icon
// shadows are off it carries the page's lift shadow, drop-shadow(0 10px 18px
// rgba(0, 0, 0, 0.5)), which fades out as it lands.
import QtQuick

Item {
    id: follower
    required property var drag
    required property var dock
    required property real dpr

    readonly property var icon: drag.icon
    readonly property bool separator: Boolean(icon && icon.separator)
    readonly property real lifted: drag.liftShadow
    readonly property bool liftShadow: !((dock.surfaceSettings.icon_shadow || {}).enabled)
    // The lift shadow is on screen (lift to the end of its landing fade). The
    // dock drops its icon glass meanwhile: the compositor shapes that blur by
    // the window's alpha and cannot tell this shadow from translucent glass.
    readonly property bool shadowShown: visible && liftShadow && lifted > 0
    // A dragged separator lights up (SeparatorLine): in over 220 ms as it
    // lifts, out with the landing: with the lift shadow's ease, or as the
    // spring settles when it swings on longer (a far drag).
    property real appear: 0
    readonly property real separatorLit: separator ? appear * Math.max(lifted, drag.settling) : 0
    onSeparatorChanged: {
        appearIn.stop();
        appear = 0;
        if (separator) appearIn.start();
    }
    NumberAnimation {
        id: appearIn
        target: follower
        property: "appear"
        to: 1
        duration: 220
        easing.type: Easing.Bezier
        easing.bezierCurve: [0.25, 0.1, 0.25, 1, 1, 1]
    }

    visible: icon !== null
    z: 60
    width: separator ? dock.geometry.separatorWidth : dock.geometry.base
    height: dock.geometry.base
    x: drag.followerX - width / 2
    y: drag.followerY - height / 2

    // translate(-50%, -50%) scale(s) scaleX(sx) scaleY(sy) skewX(k) about the
    // box centre.
    transform: Matrix4x4 {
        readonly property real a: follower.drag.followerScaleNow * follower.drag.stretchX
        readonly property real b: a * Math.tan(follower.drag.skew * Math.PI / 180)
        readonly property real d: follower.drag.followerScaleNow * follower.drag.stretchY
        readonly property real cx: follower.width / 2
        readonly property real cy: follower.height / 2
        matrix: Qt.matrix4x4(a, b, 0, cx - a * cx - b * cy,
                             0, d, 0, cy - d * cy,
                             0, 0, 1, 0,
                             0, 0, 0, 1)
    }

    component Art: Item {
        id: art
        // How lit a separator's line is (the shadow's copy stays unlit: the
        // glow adds light, which casts no shadow).
        property real lit: 0
        // The separator's vibrant line (DockTile).
        SeparatorLine {
            visible: follower.separator
            anchors.centerIn: parent
            height: follower.dock.geometry.base * 0.8
            lit: art.lit
        }
        IconImage {
            id: image
            anchors.fill: parent
            visible: !follower.separator && painted
            source: follower.icon && !follower.separator ? follower.icon.icon : ""
            // Sharp at the lifted size; the springs scale it on the GPU.
            sourceSize: Qt.size(Math.round(follower.dock.geometry.base * follower.drag.followerScale * follower.dpr),
                                Math.round(follower.dock.geometry.base * follower.drag.followerScale * follower.dpr))
            fillMode: Image.PreserveAspectFit
            mipmap: true
        }
        Rectangle {
            visible: !follower.separator && follower.icon !== null && !follower.icon.icon
            anchors.fill: parent
            radius: 12
            color: Qt.rgba(1, 1, 1, 0.14)
            Text {
                anchors.centerIn: parent
                text: follower.icon ? follower.icon.initial || "" : ""
                color: "white"
                font.family: follower.dock.systemFont || Qt.application.font.family
                font.pixelSize: 20
                font.weight: Font.DemiBold
                renderType: Text.NativeRendering
            }
        }
    }

    // The lift shadow: the art's silhouette, blurred (σ 9) and dropped 10 px,
    // all three easing to nothing with the landing. Padded 3σ plus the drop.
    Item {
        visible: follower.liftShadow && follower.lifted > 0
        x: -40
        y: -40 + 10 * follower.lifted
        width: follower.width + 80
        height: follower.height + 80
        layer.enabled: visible
        layer.smooth: true
        layer.effect: DockBlur {
            blur: 9 * follower.lifted
            shadowAlpha: 0.5 * follower.lifted
        }
        Art {
            x: 40
            y: 40
            width: follower.width
            height: follower.height
        }
    }
    Art {
        anchors.fill: parent
        lit: follower.separatorLit
    }
}
