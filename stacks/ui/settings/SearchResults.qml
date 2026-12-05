import QtQuick
import Surfboard.Stacks.Native
import "controls"
import "lib/keyboard.mjs" as Kb
import "lib/scroll-fx.mjs" as Fx
import "lib/settings-index.mjs" as Index

// The search's results, in place of the sidebar's section list while there is
// a query (docs/settings-search.md): each setting with its section's icon and
// where it lives, best first. As the section list, one Tab stop: Up/Down,
// Home/End step the highlight and open what they reach; Return or Space opens
// it again; Up from the first, or Escape, goes back to the field (`back`).
// The highlight is kept by entry id, never by place, so a new query keeps it
// on the same setting while that setting is still found; otherwise it moves
// to the top hit, which Return in the field opens.
Item {
    id: results

    // [{ entry, score }], best first (settings-search.mjs search)
    property var items: []
    property string currentId: ""
    readonly property var current: {
        const found = items.find(item => item.entry.id === currentId);
        return found ? found.entry : (items.length > 0 ? items[0].entry : null);
    }
    signal open(var entry)
    signal back()

    activeFocusOnTab: visible && items.length > 0

    onItemsChanged: {
        if (!items.some(item => item.entry.id === currentId))
            currentId = items.length > 0 ? items[0].entry.id : "";
        scroller.scrollTo(0);
    }

    function step(action) {
        const ids = items.map(item => item.entry.id);
        const index = Kb.listStep(action, ids.indexOf(currentId), ids.length);
        if (index === null) return false;
        if (ids[index] !== currentId) {
            currentId = ids[index];
            reveal(index);
            open(items[index].entry);
        }
        return true;
    }
    // the highlighted row clear of the edge fades
    function reveal(index) {
        const row = repeater.itemAt(index);
        if (!row) return;
        const target = Kb.revealTarget(rows.y + row.y, rows.y + row.y + row.height, scroller.goal(), scroller.height,
                                       scroller.bounds.hi, Fx.FADE_RANGE / 2);
        if (target !== null) scroller.glideTo(target);
    }

    Keys.onPressed: event => {
        if (event.key === Qt.Key_Escape) {
            event.accepted = true;
            results.back();
            return;
        }
        if (KeyFocus.activation(event, results)) {
            if (results.current) results.open(results.current);
            return;
        }
        const action = KeyFocus.action(event);
        if (action === "up" && results.current && results.items.length > 0
                && results.items[0].entry.id === results.currentId) {
            event.accepted = true;
            results.back();
            return;
        }
        if (results.step(action)) {
            event.accepted = true;
            KeyFocus.key();
        }
    }

    UiText {
        visible: results.items.length === 0
        width: results.width
        y: 24
        horizontalAlignment: Text.AlignHCenter
        text: "No Results"
        color: Style.inkLo
        font.weight: Font.Medium
    }

    // The scroller clips, so it reaches `margin` past the rows on every side:
    // room for the focus ring's 3 px halo round the highlighted row.
    readonly property real margin: 4
    Item {
        id: column
        x: -results.margin
        y: -results.margin
        width: results.width + 2 * results.margin
        height: results.height + 2 * results.margin
        readonly property var fade: Fx.fades(scroller.contentY, scroller.contentHeight, scroller.height)
        layer.enabled: fade.top > 0 || fade.bottom > 0
        layer.effect: ShaderEffect {
            readonly property size itemSize: Qt.size(width, height)
            readonly property real radius: 0
            readonly property real fadeTop: Fx.FADE_RANGE / 2 * column.fade.top
            readonly property real fadeBottom: Fx.FADE_RANGE / 2 * column.fade.bottom
            fragmentShader: "qrc:/surfboard/stacks/clipfade.frag.qsb"
        }

        MomentumFlickable {
            id: scroller
            width: column.width
            height: column.height
            clip: true
            contentWidth: width
            contentHeight: rows.height + 2 * results.margin

            Column {
                id: rows
                x: results.margin
                y: results.margin
                width: results.width
                spacing: 2

                Repeater {
                    id: repeater
                    model: results.items
                    Item {
                        id: row
                        required property var modelData
                        readonly property var entry: modelData.entry
                        readonly property bool active: entry.id === results.currentId
                        readonly property string where: entry.kind === "row"
                            ? entry.sectionLabel + " › " + entry.group
                            : entry.kind === "group" ? entry.sectionLabel : ""
                        width: rows.width
                        height: where ? 40 : 32
                        // Two lines: capitals to the second line's baseline sit
                        // 0.7 px above the centre, as a one-line row's do
                        // (centred by its line box), on a whole device px.
                        readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
                        readonly property real twoLineTop: Math.round(5.33 * dpr) / dpr

                        FocusRing {
                            box: Qt.rect(0, 0, row.width, row.height)
                            radius: 7
                            focused: row.active && results.activeFocus
                        }
                        Rectangle {
                            anchors.fill: parent
                            radius: 7
                            color: row.active ? Style.accent : area.containsMouse ? Qt.rgba(1, 1, 1, 0.06) : "transparent"
                        }
                        Icon {
                            x: 10
                            y: (row.height - height) / 2
                            name: Index.sectionIcon(row.entry.section)
                            size: 16
                            opacity: row.active ? 1 : 0.82 * 0.82
                        }
                        UiText {
                            x: 10 + 19 + 9
                            y: row.where ? row.twoLineTop : (row.height - height) / 2
                            width: row.width - x - 10
                            lineBox: 16
                            text: row.entry.label
                            color: row.active ? "white" : Qt.rgba(1, 1, 1, 0.82)
                            font.weight: Font.Medium
                            font.letterSpacing: 0.065
                        }
                        UiText {
                            visible: row.where !== ""
                            x: 10 + 19 + 9
                            y: row.twoLineTop + 16 + 1
                            width: row.width - x - 10
                            lineBox: 14
                            text: row.where
                            color: row.active ? Qt.rgba(1, 1, 1, 0.75) : Style.ink
                            font.pixelSize: 11
                        }
                        MouseArea {
                            id: area
                            anchors.fill: parent
                            hoverEnabled: true
                            onPressed: results.forceActiveFocus()
                            onClicked: {
                                results.currentId = row.entry.id;
                                results.open(row.entry);
                            }
                        }
                    }
                }
            }
        }
    }
}
