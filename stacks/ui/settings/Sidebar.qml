import QtQuick
import "controls"
import "lib/keyboard.mjs" as Kb
import "lib/settings-index.mjs" as Index
import "lib/settings-search.mjs" as Search

// The sidebar (SettingsApp.svelte .sidebar): window lights, the wordmark,
// the search field, the section list with its changed dots, and the
// connection line. The list is one Tab stop: Up/Down and Home/End switch the
// section at once, as the macOS System Settings sidebar does, and the chosen
// row wears the ring. While the field holds a query, its results take the
// list's place (SearchResults.qml, docs/settings-search.md).
Item {
    id: sidebar

    property string selected: "appearance"
    // section id → whether it differs from the baseline
    property var changes: ({})
    property bool connected: false
    // the window's corner radius (0 while maximized) and squircle k
    property real radius: Style.windowRadius
    property real cornerK: 0.8
    // the dock's Glass outline style: the traffic lights are glass too
    property bool glassLights: false
    // the window is maximized: the zoom light restores
    property bool maximized: false
    // The first snapshot puts its dots up at once, as the page drew them
    // with the window; changes after it fade.
    property bool settled: false
    onConnectedChanged: if (connected) Qt.callLater(() => sidebar.settled = sidebar.connected)
    readonly property alias lights: lights
    signal select(string section)
    // a search result picked: open its section and show it
    signal openResult(var entry)
    signal closeRequested()
    signal minimizeRequested()
    signal zoomRequested()

    // the search index's sections: their order, labels and icons
    readonly property var sections: Index.SECTIONS

    // the search: the index made once, the results per query
    readonly property var searchIndex: Index.entries()
    readonly property string query: search.text
    readonly property bool searching: query.trim() !== ""
    readonly property var results: searching ? Search.search(searchIndex, query) : []
    function focusSearch() {
        search.focusField();
    }
    // `/` (no Ctrl, Alt or Meta) focuses the field, from wherever the key
    // reached the window's shell: text fields take it as text first. True
    // when it did.
    function searchKey(event) {
        if (event.text !== "/" || (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))
                || Overlays.open)
            return false;
        event.accepted = true;
        focusSearch();
        return true;
    }
    // the results gone while they held focus: the section list takes it
    onSearchingChanged: if (!searching && resultList.activeFocus) list.forceActiveFocus()

    // padding 23 14 18 16; the right 1 px is the border. The window's frame
    // draws a 2 px light ring inside its left edge, so the contents sit 16 px
    // in: 14 px clear of that ring, as of the border (15 and 15 left them
    // 12.75 px from the ring and 14.75 from the border, measured: user).
    readonly property real pad: 16
    readonly property real inner: width - pad - 14 - 1

    SquircleShape {
        anchors.fill: parent
        radius: sidebar.radius
        k: sidebar.cornerK
        topRight: false
        bottomRight: false
        fillColor: Qt.rgba(0, 0, 0, 0.2)
    }
    Rectangle {
        x: sidebar.width - 1
        width: 1
        height: sidebar.height
        color: Qt.rgba(1, 1, 1, 0.07)
    }

    TrafficLights {
        id: lights
        x: sidebar.pad + 10
        y: 23
        glass: sidebar.glassLights
        restore: sidebar.maximized
        onClose: sidebar.closeRequested()
        onMinimize: sidebar.minimizeRequested()
        onZoom: sidebar.zoomRequested()
    }

    // The wordmark at the page's size and place: 28.5 device px tall at 1.5,
    // half a px off the grid, so resampled, as WebKit's is (edge contrast
    // measured equal, rig 2026-11-01); snapping it to whole device px only
    // gained 3-6 % at a 2-3 % size change.
    Image {
        x: sidebar.pad + 10
        y: 72 + (28 - height) / 2
        height: 19
        width: height * 200 / 22
        source: Qt.resolvedUrl("assets/wordmark.svg")
        sourceSize: Qt.size(width, height)
        smooth: true
    }

    // Under the wordmark: 16 px below its box, 12 above the list.
    SearchField {
        id: search
        x: sidebar.pad
        y: 116
        width: sidebar.inner
        glass: sidebar.glassLights
        onAccepted: if (resultList.current) sidebar.openResult(resultList.current)
        // into the results, or with no query the sections; none found: stay
        onDown: {
            if (sidebar.results.length > 0) resultList.forceActiveFocus();
            else if (!sidebar.searching) list.forceActiveFocus();
        }
        onLeave: list.forceActiveFocus()
    }

    SearchResults {
        id: resultList
        visible: sidebar.searching
        x: sidebar.pad
        y: list.y
        width: sidebar.inner
        // to the status line
        height: sidebar.height - y - 18 - 5 - 13 - 12
        items: sidebar.results
        onOpen: entry => sidebar.openResult(entry)
        onBack: search.focusEnd()
    }

    Item {
        id: list
        objectName: "sectionList"
        x: sidebar.pad
        y: 160
        width: sidebar.inner
        height: rows.height
        visible: !sidebar.searching
        activeFocusOnTab: visible

        Keys.onPressed: event => {
            // Space and Return: the focused row is already the chosen one
            if (KeyFocus.activation(event, list)) return;
            const ids = sidebar.sections.map(section => section.id);
            const index = Kb.listStep(KeyFocus.action(event), ids.indexOf(sidebar.selected), ids.length);
            if (index === null) return;
            event.accepted = true;
            KeyFocus.key();
            if (ids[index] !== sidebar.selected) sidebar.select(ids[index]);
        }

        Column {
            id: rows
            width: parent.width
            spacing: 4

            Repeater {
                model: sidebar.sections
                Item {
                    id: entry
                    required property var modelData
                    readonly property bool active: modelData.id === sidebar.selected
                    readonly property bool changed: sidebar.changes[modelData.id] === true
                    width: parent.width
                    height: 32

                    FocusRing {
                        box: Qt.rect(0, 0, entry.width, entry.height)
                        radius: 7
                        focused: entry.active && list.activeFocus
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: 7
                        color: entry.active ? Style.accent : area.containsMouse ? Qt.rgba(1, 1, 1, 0.06) : "transparent"
                    }
                    Icon {
                        x: 10
                        anchors.verticalCenter: parent.verticalCenter
                        name: entry.modelData.icon
                        size: 16
                        // currentColor at 82 % under an 82 % opacity
                        opacity: entry.active ? 1 : 0.82 * 0.82
                    }
                    // centred by the grid, not a line-height: no floored leading
                    UiText {
                        x: 10 + 19 + 9
                        y: (parent.height - height) / 2
                        width: parent.width - x - 10
                        text: entry.modelData.label
                        color: entry.active ? "white" : Qt.rgba(1, 1, 1, 0.82)
                        font.weight: Font.Medium
                        font.letterSpacing: 0.065
                    }
                    Item {
                        x: parent.width - 10 - 6
                        y: (parent.height - 6) / 2
                        width: 6
                        height: 6
                        opacity: entry.changed ? 1 : 0
                        visible: opacity > 0
                        Behavior on opacity {
                            id: dotFade
                            enabled: sidebar.settled
                            NumberAnimation { duration: dotFade.targetValue > 0 ? 150 : 200 }
                        }
                        BoxShadow {
                            box: Qt.rect(0, 0, 6, 6)
                            radius: 3
                            blur: 7
                            color: entry.active ? Qt.rgba(1, 1, 1, 0.4) : Qt.rgba(90 / 255, 200 / 255, 250 / 255, 0.48)
                        }
                        Rectangle {
                            anchors.fill: parent
                            radius: 3
                            color: entry.active ? "white" : Style.changed
                        }
                    }
                    MouseArea {
                        id: area
                        anchors.fill: parent
                        hoverEnabled: true
                        onPressed: list.forceActiveFocus()
                        onClicked: sidebar.select(entry.modelData.id)
                    }
                }
            }
        }
    }

    // the quiet macOS status line at the bottom
    Item {
        x: sidebar.pad + 12
        y: sidebar.height - 18 - 5 - 13
        height: 13
        width: sidebar.inner - 24
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 7
            height: 7
            radius: 3.5
            color: sidebar.connected ? "#35c759" : Qt.rgba(1, 1, 1, 0.22)
            Behavior on color { ColorAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.ease } }
        }
        UiText {
            x: 7 + 7
            lineBox: 13
            text: sidebar.connected ? "Dock connected" : "Waiting for dock…"
            color: Style.ink
            font.pixelSize: 11
            font.weight: Font.Medium
        }
    }
}
