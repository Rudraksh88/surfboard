import QtQuick
import ".."

// Outline style: Dual or Glass as two thumbnails (OutlineStyleRow.svelte).
// The dock plate shows a plate with icons over the wallpaper (pre-rendered
// from the page's SVG); the tooltip and the Grid show photographed pills.
FormRow {
    id: row

    property bool photos: false

    readonly property var options: [
        { value: "dual", label: "Dual", hint: "Classic dual outlines" },
        { value: "glass", label: "Glass", hint: "Liquid glass" },
    ]

    label: "Outline style"
    key: "outline_style"
    format: v => v === "glass" ? "Glass" : v === "dual" ? "Dual" : String(v)
    alignTop: true
    padBottom: 12

    Row {
        spacing: 10
        Repeater {
            model: row.options
            Item {
                id: option
                required property var modelData
                readonly property bool selected: row.current === modelData.value
                width: 120
                height: 68 + 10 + caption.height

                Image {
                    id: thumb
                    width: 120
                    height: 68
                    source: Qt.resolvedUrl("../assets/" + (row.photos ? "outline-" : "plate-") + option.modelData.value + ".webp")
                    sourceSize: Qt.size(360, 204)
                    fillMode: Image.PreserveAspectCrop
                    smooth: true
                    mipmap: true
                    // the 8 px corners the page clipped with overflow: hidden
                    layer.enabled: true
                    layer.effect: ShaderEffect {
                        readonly property size itemSize: Qt.size(width, height)
                        readonly property real radius: 8
                        readonly property real fadeTop: 0
                        readonly property real fadeBottom: 0
                        fragmentShader: "qrc:/surfboard/stacks/clipfade.frag.qsb"
                    }
                }
                // the hairline sits above the image: 1 px, 2 px accent when chosen
                Rectangle {
                    anchors.fill: thumb
                    radius: 8
                    color: "transparent"
                    border.width: option.selected ? 2 : 1
                    border.color: option.selected ? Style.accent
                                : area.containsMouse ? Qt.rgba(1, 1, 1, 0.22) : Qt.rgba(1, 1, 1, 0.1)
                    Behavior on border.color { ColorAnimation { duration: 140; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
                }
                UiText {
                    id: caption
                    anchors.horizontalCenter: thumb.horizontalCenter
                    y: 68 + 10
                    text: option.modelData.label
                    color: option.selected ? Style.inkHi : Style.inkLo
                    font.pixelSize: 12
                    font.weight: Style.labelWeight
                    elide: Text.ElideNone
                    Behavior on color { ColorAnimation { duration: 140; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
                }
                MouseArea {
                    id: area
                    anchors.fill: parent
                    hoverEnabled: true
                    onPressed: option.forceActiveFocus()
                    onClicked: if (!option.selected) row.sendCommit(option.modelData.value)
                    Tip { text: option.modelData.hint }
                }
            }
        }
    }
}
