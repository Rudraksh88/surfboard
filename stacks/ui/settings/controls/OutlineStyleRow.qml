import QtQuick
import ".."

// Outline style: Dual or Glass as two thumbnails (OutlineStyleRow.svelte).
// The dock plate shows a plate with icons over the wallpaper (pre-rendered
// from the page's SVG); the tooltip and the Grid show photographed pills.
// A radio group, as the page's: the chosen thumbnail is the one Tab stop (the
// first while neither is chosen), the arrows choose the other and move focus
// with it, Space or Return chooses the focused one.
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

    readonly property int chosenIndex: row.options.findIndex(option => option.value === row.current)

    function choose(index) {
        if (row.options[index].value !== row.current) row.sendCommit(row.options[index].value);
    }

    Row {
        spacing: 10
        Repeater {
            id: optionItems
            model: row.options
            Item {
                id: option
                required property var modelData
                required property int index
                readonly property bool selected: row.current === modelData.value
                readonly property bool ringed: activeFocus && KeyFocus.visible
                activeFocusOnTab: selected || (row.chosenIndex < 0 && index === 0)
                Keys.onPressed: event => {
                    if (KeyFocus.activation(event, option)) {
                        row.choose(option.index);
                        return;
                    }
                    const action = KeyFocus.action(event);
                    const step = action === "left" || action === "up" ? -1
                               : action === "right" || action === "down" ? 1 : 0;
                    if (step === 0) return;
                    event.accepted = true;
                    KeyFocus.key();
                    const next = (option.index + step + row.options.length) % row.options.length;
                    optionItems.itemAt(next).forceActiveFocus();
                    row.choose(next);
                }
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
                // :focus-visible: 2 px accent like the chosen one, and the ring
                FocusRing {
                    box: Qt.rect(thumb.x, thumb.y, thumb.width, thumb.height)
                    radius: 8
                    focused: option.activeFocus
                }
                // the hairline sits above the image: 1 px, 2 px accent when chosen
                Rectangle {
                    anchors.fill: thumb
                    radius: 8
                    color: "transparent"
                    border.width: option.selected || option.ringed ? 2 : 1
                    border.color: option.selected || option.ringed ? Style.accent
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
                    onClicked: row.choose(option.index)
                    Tip { text: option.modelData.hint }
                }
            }
        }
    }
}
