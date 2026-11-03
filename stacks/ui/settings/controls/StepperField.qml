import QtQuick
import ".."

// The kit's "Stepper/Inside Field": a 24 px value field with a 19 px chevron
// column. The row owns the value logic; this is the field and its buttons.
// The field is a Tab stop (the chevrons are not, as on the page); Up/Down step
// like the chevrons, Return settles and keeps the field, and Escape cancels a
// `dirty` edit, else goes on to close the window.
Item {
    id: field

    property string text
    property bool collapsed: false
    // an edit Escape would cancel: typed text, or a step not yet committed
    property bool dirty: false
    readonly property alias input: input
    signal edited(string text)
    signal focused()
    signal settled()
    signal cancelled()
    signal stepped(int direction)

    implicitWidth: 67
    implicitHeight: 24
    opacity: collapsed ? 0.55 : 1

    // focus ring: 0 0 0 3px accent-soft
    Rectangle {
        visible: input.activeFocus
        x: -3
        y: -3
        width: parent.width + 6
        height: parent.height + 6
        radius: Style.controlRadius + 3
        color: "transparent"
        border.width: 3
        border.color: Style.accentSoft
    }
    Box {
        id: frame
        anchors.fill: parent
        radius: Style.controlRadius
        color: Style.fieldBg
        borderWidth: 1
        borderColor: input.activeFocus ? Style.accentLine : Qt.rgba(1, 1, 1, 0.08)
        Behavior on borderColor { ColorAnimation { duration: 120; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
    }
    // inset shadows sit inside the border (the padding box)
    BoxShadow {
        box: Qt.rect(1, 1, field.width - 2, field.height - 2)
        radius: Style.controlRadius - 1
        insetShadow: true
        offsetY: 1
        blur: 1.5
        color: Qt.rgba(0, 0, 0, 0.18)
    }

    TextInput {
        id: input
        x: 1 + 5
        width: 46 - 10
        height: field.height
        enabled: !field.collapsed
        verticalAlignment: TextInput.AlignVCenter
        horizontalAlignment: TextInput.AlignRight
        color: Style.inkHi
        selectionColor: Style.accent
        selectedTextColor: "white"
        renderType: Text.QtRendering
        font.hintingPreference: Font.PreferNoHinting
        font.family: Style.fontUi
        font.pixelSize: 12
        font.weight: Style.labelWeight
        font.features: { "tnum": 1 }
        clip: true
        // WebKit's number input takes only what a number can contain
        validator: RegularExpressionValidator { regularExpression: /[-+0-9.eE]*/ }
        text: field.text
        onTextEdited: field.edited(text)
        activeFocusOnTab: true
        onActiveFocusChanged: activeFocus ? field.focused() : field.settled()
        Keys.onReturnPressed: event => { field.settled(); selectAll(); }
        Keys.onEnterPressed: event => { field.settled(); selectAll(); }
        Keys.onEscapePressed: event => {
            if (field.dirty) field.cancelled();
            else event.accepted = false;
        }
        Keys.onUpPressed: event => { KeyFocus.key(); field.stepped(1); }
        Keys.onDownPressed: event => { KeyFocus.key(); field.stepped(-1); }
    }

    Item {
        id: stepper
        x: field.width - 1 - width
        y: 1
        width: 19
        height: field.height - 2
        enabled: !field.collapsed

        Rectangle {
            width: 1
            height: parent.height
            color: Qt.rgba(1, 1, 1, 0.05)
        }
        Repeater {
            model: [1, -1]
            Item {
                id: button
                required property int modelData
                required property int index
                x: 1
                y: index * height
                width: stepper.width - 1
                height: stepper.height / 2
                // the right column's corners are the field's
                Rectangle {
                    anchors.fill: parent
                    topRightRadius: button.index === 0 ? Style.controlRadius - 1 : 0
                    bottomRightRadius: button.index === 1 ? Style.controlRadius - 1 : 0
                    color: press.pressed ? Qt.rgba(1, 1, 1, 0.16)
                         : press.containsMouse ? Qt.rgba(1, 1, 1, 0.11) : Qt.rgba(1, 1, 1, 0.055)
                    Behavior on color { ColorAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.easeOut } }
                }
                Icon {
                    anchors.centerIn: parent
                    folder: "glyphs"
                    name: button.modelData > 0 ? "stepper-up" : "stepper-down"
                    size: 9
                    opacity: press.containsMouse ? 0.85 : 0.4
                    Behavior on opacity { NumberAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.easeOut } }
                }
                MouseArea {
                    id: press
                    anchors.fill: parent
                    hoverEnabled: true
                    // a button press takes focus from the field, settling it
                    onPressed: field.forceActiveFocus()
                    onClicked: field.stepped(button.modelData)
                }
            }
        }
        Rectangle {
            x: 1 + 3
            y: Math.floor(parent.height / 2)
            width: parent.width - 1 - 6
            height: 1
            color: Qt.rgba(1, 1, 1, 0.07)
        }
    }
}
