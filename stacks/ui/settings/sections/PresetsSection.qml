import QtQuick
import ".."
import "../controls"
import "../lib/dates.mjs" as Dates
import "../lib/preset-label.mjs" as Label

// Presets (PresetsSection.svelte): the current baseline, export options,
// saving, and the saved presets with the notice line. Everything here is a
// page message to the host (`send`); import, export and delete go on through
// host dialogs. The typed name and Include pins are this page's own state:
// echoes leave them alone, and making the page again (another section, a
// reopen) starts them empty and off, as the page's component did.
Column {
    id: section

    // `{ name, saved_ms, version }` per preset; empty until the window's
    // bindings land (they evaluate after ours)
    property var presets: []
    property string presetsDir
    property var activePreset: null
    property bool changed: false
    // host.presetNotice: `{ tone, text }`, self-clearing after 9 s
    property var notice: null
    // the user's time format (LC_TIME); tests pin it
    property var words: Dates.localeWords(Qt.locale())
    // the subtitles' clock, read again with each list from the host
    property real now: Date.now()
    signal send(var message)

    // Sharing a dock layout is always an explicit per-window choice.
    property bool includePins: false

    // Rows are made again only when the names change: an echo of the same
    // list updates them in place (hover included).
    property var names: []
    function syncNames() {
        const next = Label.presetNames(presets);
        if (next.join("\n") !== names.join("\n")) names = next;
    }
    onPresetsChanged: {
        now = Date.now();
        syncNames();
    }

    function save() {
        const name = nameField.text.trim();
        if (!name) return;
        section.send({ type: "savepreset", name: name });
        nameField.text = "";
    }
    function exportPreset(name) {
        section.send(name
            ? { type: "exportpreset", name: name, include_pins: section.includePins === true }
            : { type: "exportpreset", include_pins: section.includePins === true });
    }

    spacing: 22

    GroupBlock {
        width: section.width
        title: "Current baseline"
        hasReset: false
        footnote: "Loading a preset makes it the baseline used by the blue changed-value dots. Factory defaults become the baseline after restoring defaults."

        ActionRow {
            label: section.activePreset === null ? "Factory defaults" : section.activePreset
            hint: section.changed ? "Current settings contain changes" : "Current settings match this baseline"

            // a fixed slot, so the dot and the check swap without moving
            // anything: each fades in over 150 ms and out over 200 ms
            Item {
                anchors.verticalCenter: parent.verticalCenter
                width: 16
                height: 16
                Item {
                    x: 5
                    y: 5
                    width: 6
                    height: 6
                    opacity: section.changed ? 1 : 0
                    visible: opacity > 0
                    // timed by where it goes: a duration bound to `changed`
                    // could update after the fade had started
                    Behavior on opacity {
                        id: dotFade
                        NumberAnimation { duration: dotFade.targetValue > 0 ? 150 : 200 }
                    }
                    BoxShadow {
                        box: Qt.rect(0, 0, 6, 6)
                        radius: 3
                        blur: 7
                        color: Qt.rgba(90 / 255, 200 / 255, 250 / 255, 0.45)
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: 3
                        color: Style.changed
                    }
                }
                Icon {
                    x: 1
                    y: 1
                    name: "check-match"
                    size: 14
                    opacity: section.changed ? 0 : 1
                    visible: opacity > 0
                    Behavior on opacity {
                        id: checkFade
                        NumberAnimation { duration: checkFade.targetValue > 0 ? 150 : 200 }
                    }
                }
            }
            RowButton {
                anchors.verticalCenter: parent.verticalCenter
                text: "Export…"
                icon: "arrow-up-right"
                tip: "Write the settings the dock is running right now to a file"
                onClicked: section.exportPreset(null)
            }
            RowButton {
                anchors.verticalCenter: parent.verticalCenter
                text: "Restore defaults"
                icon: "rotate-ccw"
                onClicked: section.send({ type: "loaddefaults" })
            }
        }
    }

    GroupBlock {
        width: section.width
        title: "Export options"
        hasReset: false
        footnote: "Off by default. Local-file and oversized icon overrides stay on this computer; importing pin-bearing files asks whether to merge or replace."

        // not a setting: no channel, no baseline, no changed dot
        ToggleRow {
            label: "Include pins"
            hint: "Embed a portable copy of the dock layout in exported files"
            current: section.includePins
            onCommit: value => section.includePins = value
        }
    }

    GroupBlock {
        width: section.width
        title: "Save current settings"
        hasReset: false
        footnote: "Saving with an existing name replaces that preset and captures all dock appearance, layout, behavior, preview, and menu settings."

        // .save-row: the field and the button, 8 px apart, padding 10/12/10/14
        Item {
            width: parent.width
            height: 10 + 26 + 10
            TextField {
                id: nameField
                x: 14
                y: 10
                width: saveButton.x - 8 - x
                height: 26
                maximumLength: 48
                placeholder: "Preset name"
                onAccepted: section.save()
            }
            RowButton {
                id: saveButton
                x: parent.width - 12 - width
                y: 10
                text: "Save preset"
                enabled: nameField.text.trim() !== ""
                onClicked: section.save()
            }
        }
    }

    GroupBlock {
        id: saved
        width: section.width
        title: "Saved presets"
        count: String(section.names.length)
        hasReset: false
        // The folder in the mono face, ink colour. Qt rounds font sizes to
        // whole px (10.5 came out 11, 4.7 % wider, and the lines broke early):
        // 10 px with 0.3 px spacing has the page's 6.3 px advance.
        footnoteFormat: Text.RichText
        footnote: "An imported preset only joins this list — your current settings and the baseline stay as they are until you load it."
            + (section.presetsDir
                ? " Each one is a file in <span style=\"font-family:'" + Style.fontMono + "'; font-size:10px; letter-spacing:0.3px\"><font color=\"#8cffffff\">"
                    + Label.escapeHtml(section.presetsDir) + "</font></span>, so dropping a preset in that folder installs it."
                : "")

        actions: [
            GhostButton {
                anchors.verticalCenter: parent.verticalCenter
                icon: "refresh-cw"
                tip: "Re-read the presets folder"
                onClicked: section.send({ type: "rescanpresets" })
            },
            RowButton {
                anchors.verticalCenter: parent.verticalCenter
                text: "Import preset…"
                icon: "arrow-down-left"
                onClicked: section.send({ type: "importpreset" })
            }
        ]

        Repeater {
            model: section.names
            ActionRow {
                id: presetRow
                required property int index
                required property string modelData
                readonly property var preset: section.presets[index] || ({ name: modelData })
                readonly property bool active: modelData === section.activePreset

                label: modelData
                hint: Label.presetRowSubtitle(preset, active, section.changed, section.now, section.words)
                leadWidth: 18
                tint: active ? Qt.rgba(90 / 255, 200 / 255, 250 / 255, 0.035) : "transparent"
                lead: Icon {
                    x: 1.5
                    y: 1.5
                    visible: presetRow.active
                    name: "check-active"
                    size: 13
                }

                RowButton {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Load"
                    enabled: !(presetRow.active && !section.changed)
                    onClicked: section.send({ type: "loadpreset", name: presetRow.modelData })
                }
                IconButton {
                    anchors.verticalCenter: parent.verticalCenter
                    icon: "arrow-up-right"
                    tip: "Export “" + presetRow.modelData + "” to a file"
                    onClicked: section.exportPreset(presetRow.modelData)
                }
                IconButton {
                    anchors.verticalCenter: parent.verticalCenter
                    icon: "trash"
                    danger: true
                    onClicked: section.send({ type: "deletepreset", name: presetRow.modelData })
                }
            }
        }

        // .empty-state: 54 px, centred
        Item {
            visible: section.names.length === 0
            width: parent.width
            height: 54
            UiText {
                anchors.horizontalCenter: parent.horizontalCenter
                y: (parent.height - height) / 2
                text: "No saved presets yet"
                color: Style.inkLo
                font.pixelSize: 12
                elide: Text.ElideNone
            }
        }

        trailerShown: noticeLine.opacity > 0

        // The answers with no dialog to land in (a finished export, an
        // unreadable or foreign file): one line under the footnote, the last
        // of the section, so nothing above it moves. Middle elision: the head
        // shrinks, the tail (the file name) never does; the full text is its
        // tooltip. Fades in over 150 ms and out over 250 ms with its text.
        trailer: Item {
            id: noticeLine
            property var shown: null
            readonly property var parts: Label.noticeParts(shown ? shown.text : "")
            readonly property color ink: shown && shown.tone === "error" ? "#ff8a8d" : Style.ink

            y: 4
            width: saved.width
            height: tail.height
            clip: true
            opacity: section.notice ? 1 : 0
            Behavior on opacity {
                id: noticeFade
                NumberAnimation { duration: noticeFade.targetValue > 0 ? 150 : 250 }
            }

            Connections {
                target: section
                function onNoticeChanged() { if (section.notice) noticeLine.shown = section.notice; }
            }
            Component.onCompleted: if (section.notice) shown = section.notice

            UiText {
                id: head
                x: 3
                width: Math.max(0, Math.min(Math.ceil(implicitWidth * 64) / 64,
                                            noticeLine.width - 6 - tail.width))
                visible: width > 0
                lineBox: 11 * 1.45
                text: noticeLine.parts.head
                color: noticeLine.ink
                font.pixelSize: 11
            }
            UiText {
                id: tail
                x: head.x + head.width
                width: Math.ceil(implicitWidth * 64) / 64
                lineBox: 11 * 1.45
                text: noticeLine.parts.tail
                color: noticeLine.ink
                font.pixelSize: 11
                elide: Text.ElideNone
            }
            Tip { text: noticeLine.shown ? noticeLine.shown.text : "" }
        }
    }
}
