import QtQuick
import ".."
import "../controls"
import "../lib/dates.mjs" as Dates
import "../lib/updates.mjs" as Updates

// Updates (UpdatesSection.svelte): the about hero, the build's state against
// the source tree and the update command, and the About links. `status` is
// the host's UpdatesStatus probe, null until the first one lands. Checking
// lasts until any fresh status arrives; Copied shows for 1.6 s.
Column {
    id: section

    // host.updatesStatus
    property var status: null
    // the user's time format (LC_TIME); tests pin it
    property var words: Dates.localeWords(Qt.locale())
    // the window's clipboard; true once the text is on it
    property var copyText: text => false
    signal send(var message)

    readonly property string command: Updates.updateCommand(status)

    property bool checking: false
    onStatusChanged: checking = false
    function check() {
        checking = true;
        section.send({ type: "checkupdates" });
    }

    property bool copied: false
    function copyCommand() {
        // no "Copied" for a copy that did not happen
        if (!copyText(command)) {
            copiedTimer.stop();
            copied = false;
            return;
        }
        copied = true;
        copiedTimer.restart();
    }
    Timer {
        id: copiedTimer
        interval: 1600
        onTriggered: section.copied = false
    }

    spacing: 22

    // .about-hero: the icon (its own squircle, rim and margin, shadowed along
    // its alpha), the wordmark, and the version with its build tag; padding
    // 16 0 10, items 6 apart
    Item {
        id: hero
        readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
        readonly property real iconX: (width - 76) / 2

        width: section.width
        height: 165

        // drop-shadow(0 10px 26px .38) drop-shadow(0 1px 3px .3), rendered
        // from the icon's alpha (assets: the rig's settingsqml/tools/hero.py)
        // at 1.5x, the user's scale: a larger file scaled down at run time
        // kept about 20 MiB in this process. It is a blur, so any other
        // scale resamples it harmlessly.
        Image {
            x: hero.iconX - 84
            y: 16 - 84
            width: 244
            height: 244
            source: Qt.resolvedUrl("../assets/app-icon-shadow.png")
            sourceSize: Qt.size(Math.ceil(244 * hero.dpr), Math.ceil(244 * hero.dpr))
            smooth: true
        }
        Image {
            x: hero.iconX
            y: 16
            width: 76
            height: 76
            source: Qt.resolvedUrl("../assets/app-icon.png")
            // raster sizes are device px; area-averaged from the 3x master
            sourceSize: Qt.size(Math.round(76 * hero.dpr), Math.round(76 * hero.dpr))
            smooth: true
        }
        Image {
            y: 16 + 76 + 9 + 6 + 5
            height: 15
            width: height * 200 / 22
            x: (hero.width - width) / 2
            source: Qt.resolvedUrl("../assets/wordmark.svg")
            sourceSize: Qt.size(width, height)
            smooth: true
        }

        Item {
            readonly property real textWidth: Math.ceil(version.implicitWidth * 64) / 64
            x: (hero.width - width) / 2
            y: 16 + 76 + 9 + 6 + 25 + 6
            width: textWidth + 6 + tag.width
            height: 17
            UiText {
                id: version
                // Caps level with the tag's: on the tag label's baseline these
                // 11 px caps rose above its 9 px ones by half the difference
                // in cap height (0.705 em x 2 px / 2).
                y: 1.5 + 0.7
                lineBox: 14
                text: Updates.versionText(section.status)
                color: Style.ink
                font.pixelSize: 11
                elide: Text.ElideNone
            }
            // .tag: 1.5/7 padding, a pill with an inset ring
            Box {
                id: tag
                x: parent.textWidth + 6
                width: 7 + Math.ceil(tagText.implicitWidth * 64) / 64 + 7
                height: 17
                radius: 8.5
                color: Qt.rgba(1, 1, 1, 0.08)
                borderWidth: 1
                borderColor: Qt.rgba(1, 1, 1, 0.07)
                UiText {
                    id: tagText
                    x: 7
                    y: 1.5
                    lineBox: 14
                    text: Updates.buildTag(section.status).toUpperCase()
                    color: Style.ink
                    font.pixelSize: 9
                    // CSS 590: WebKit's fontconfig bucket is semibold
                    font.weight: Font.DemiBold
                    font.letterSpacing: 0.5
                    elide: Text.ElideNone
                }
            }
        }
    }

    GroupBlock {
        width: section.width
        title: "Software update"
        hasReset: false
        footnote: Updates.updateFootnote(section.status)

        ActionRow {
            label: Updates.statusTitle(section.status)
            hint: Updates.statusHint(section.status)
            RowButton {
                anchors.verticalCenter: parent.verticalCenter
                text: section.checking ? "Checking…" : "Check for Updates"
                enabled: section.status !== null && !section.checking
                onClicked: section.check()
            }
        }
        ActionRow {
            label: "This build"
            hint: Updates.buildLine(section.status, section.words)
        }
        ActionRow {
            label: "Update from source"
            hint: section.command
            hintMono: true
            RowButton {
                anchors.verticalCenter: parent.verticalCenter
                text: section.copied ? "Copied" : "Copy Command"
                icon: section.copied ? "check-copied" : "copy"
                iconOpacity: section.copied ? 1 : 0.85
                onClicked: section.copyCommand()
            }
        }
    }

    GroupBlock {
        width: section.width
        title: "About"
        hasReset: false
        footnote: "Rust · Qt Quick · Quickshell · GTK4. Open source — issues and pull requests welcome."

        ActionRow {
            label: "Rudraksh Tripathi"
            hint: "Design and development"
            RowButton {
                anchors.verticalCenter: parent.verticalCenter
                text: "GitHub"
                icon: "arrow-up-right"
                onClicked: section.send({ type: "openurl", url: Updates.DEV_URL })
            }
        }
        ActionRow {
            label: "Source code"
            hint: "github.com/Rudraksh88/surfboard"
            RowButton {
                anchors.verticalCenter: parent.verticalCenter
                text: "Open"
                icon: "arrow-up-right"
                onClicked: section.send({ type: "openurl", url: Updates.REPO_URL })
            }
        }
        ActionRow {
            label: "Report an issue"
            hint: "Bugs, papercuts and ideas"
            RowButton {
                anchors.verticalCenter: parent.verticalCenter
                text: "Open"
                icon: "arrow-up-right"
                onClicked: section.send({ type: "openurl", url: Updates.ISSUES_URL })
            }
        }
    }
}
