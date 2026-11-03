import QtQuick
import ".."

// One Per-app Recent Files rule (FilesSection.svelte .app-rule): the app's
// icon in a 24 px tile (or its initial), its name with the changed dot (no
// restore), its id in the mono face, and a compact Automatic / Always on /
// Always off pop-up. Every rule row follows the search row, so it has a
// hairline.
Item {
    id: row

    // { app_id, name, icon }: the icon is a data URI or null
    property var application: ({ app_id: "", name: "", icon: null })
    property string mode: "auto"
    property var options: []
    property bool changed: false
    signal chosen(string mode)

    // Made and bound: a dot that appears from here on came from a change.
    property bool settled: false
    Component.onCompleted: settled = true

    readonly property bool first: !parent || parent.visibleChildren[0] === row
    readonly property real rule: first ? 0 : 1
    readonly property real contentTop: rule + Style.rowPadY
    readonly property real contentHeight: height - contentTop - Style.rowPadY
    readonly property real textNudge: Style.rowTextNudge(Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio)
    function place(itemHeight) {
        return contentTop + (contentHeight - itemHeight) / 2;
    }

    width: parent ? parent.width : 0
    implicitHeight: Math.max(Style.rowMinHeight,
                             contentTop + Math.max(24, copy.height, menu.height) + Style.rowPadY)

    Rectangle {
        visible: !row.first
        width: row.width
        height: 1
        color: Style.hairline
    }

    Rectangle {
        x: Style.rowPadX
        y: row.place(24)
        width: 24
        height: 24
        radius: 6
        color: Qt.rgba(1, 1, 1, 0.08)

        // object-fit: contain in 20 px, decoded off the GUI thread at that
        // size in device pixels (decoded at 20, it was upscaled and soft).
        // One texel per device pixel, so nearest sampling stays sharp where
        // a row puts the tile on half a device pixel (WebKit snaps it).
        Image {
            id: icon
            readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
            x: 2
            y: 2
            width: 20
            height: 20
            source: row.application.icon || ""
            sourceSize: Qt.size(Math.ceil(20 * dpr), Math.ceil(20 * dpr))
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            smooth: false
        }
        UiText {
            visible: !row.application.icon || icon.status === Image.Error
            anchors.centerIn: parent
            text: row.application.name.slice(0, 1).toUpperCase()
            color: Style.ink
            font.pixelSize: 11
            font.weight: Font.DemiBold
            elide: Text.ElideNone
        }
    }

    Item {
        id: copy
        x: Style.rowPadX + 24 + 10
        y: row.place(height) + row.textNudge
        width: menu.x - 10 - x
        height: Style.labelLine + 1 + appId.height

        UiText {
            id: name
            width: Math.min(implicitWidth, copy.width - (dot.active ? 7 + 6 : 0))
            lineBox: Style.labelLine
            text: row.application.name
            font.weight: Style.labelWeight
        }
        // made only while the rule differs (and through its fade-out)
        Loader {
            id: dot
            x: name.width + 7
            y: (Style.labelLine - 6) / 2
            active: row.changed || fading.running
            sourceComponent: ChangedDot { changed: row.changed; fadeIn: row.settled }
        }
        Timer {
            id: fading
            interval: 200
        }
        Connections {
            target: row
            function onChangedChanged() { if (!row.changed) fading.restart(); }
        }
        UiText {
            id: appId
            y: Style.labelLine + 1
            width: copy.width
            text: row.application.app_id
            color: Style.inkLo
            font.family: Style.fontMono
            font.pixelSize: 10
            font.weight: Font.DemiBold
            font.letterSpacing: 0.3
            font.features: { "zero": 1 }
        }
    }

    PopupButton {
        id: menu
        x: row.width - Style.rowPadX - width
        y: row.place(height)
        compact: true
        value: row.mode
        options: row.options
        onChosen: value => row.chosen(value)
    }
}
