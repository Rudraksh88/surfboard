import QtQuick
import ".."
import "../controls"
import "../lib/settings-baseline.mjs" as Baseline
import "../lib/recent-rules.mjs" as Rules

// Files and menus (FilesSection.svelte): Recent Files and the context menus on
// the files-menu channel, and the per-app Recent Files rules, which go out as
// the page's `recentoverride` message.
Column {
    id: section

    // empty until the window's bindings land (they evaluate after ours)
    property var recentFiles: ({})
    property var menus: ({})
    property var baseRecent: ({})
    property var baseMenus: ({})
    property var catalog: []
    property var channel
    // enabled is null for Automatic
    signal overrideChosen(string appId, var enabled)

    // The rows' values under their patch keys, read as the page read them
    // (Recent Files and the media/places rows default on, arrows off); each
    // group's reset commits its baseline object.
    function recentRows(recent) {
        return { recent_enabled: recent.enabled !== false, recent_limit: recent.limit };
    }
    function menuRows(menus) {
        return {
            arrows: menus.arrows === true,
            media_controls: menus.media_controls !== false,
            places_and_devices: menus.places_and_devices !== false,
        };
    }
    readonly property var recent: recentRows(recentFiles)
    readonly property var baseRecentRows: recentRows(baseRecent)
    readonly property var menu: menuRows(menus)
    readonly property var baseMenuRows: menuRows(baseMenus)

    readonly property var overrides: recentFiles.app_overrides || {}
    readonly property var baseOverrides: baseRecent.app_overrides || {}
    readonly property var applications: Rules.ruleApplications(catalog, overrides, baseOverrides)
    readonly property string search: searchField.text
    readonly property bool anyMatch: applications.some(application => Rules.matches(application, search))

    // The rule rows are made again only when the set of apps changes: values
    // update in place, and the search hides rows rather than remaking them
    // (each one decodes its icon).
    property var ruleIds: []
    onApplicationsChanged: {
        const ids = applications.map(application => application.app_id);
        if (ids.join("\n") !== ruleIds.join("\n")) ruleIds = ids;
    }

    function addCustomRule() {
        const appId = idField.text.trim();
        if (!appId) return;
        section.overrideChosen(appId, true);
        idField.text = "";
        searchField.text = "";
    }

    spacing: 22

    GroupBlock {
        width: section.width
        title: "Recent files"
        resettable: !Baseline.settingsEqual(section.recent, section.baseRecentRows)
        resetTip: resettable ? "Restore recent files baseline" : "Recent files match the preset baseline"
        onReset: section.channel.commitPatch(section.recentRows(section.baseRecent))
        footnote: "History stays app-scoped and private; disabled apps contribute no menu work."
        ToggleRow { source: section.recent; base: section.baseRecentRows; channel: section.channel
            key: "recent_enabled"; label: "Show Recent Files"; hint: "App-specific document history in dock menus" }
        SliderRow { source: section.recent; base: section.baseRecentRows; channel: section.channel
            key: "recent_limit"; label: "Items per application"; hint: "Maximum entries in the Recents submenu"
            min: 1; max: 10 }
    }

    GroupBlock {
        width: section.width
        title: "Context menus"
        resettable: !Baseline.settingsEqual(section.menu, section.baseMenuRows)
        resetTip: resettable ? "Restore menu baseline" : "Menus match the preset baseline"
        onReset: section.channel.commitPatch(section.menuRows(section.baseMenus))
        ToggleRow { source: section.menu; base: section.baseMenuRows; channel: section.channel
            key: "arrows"; label: "Show menu arrows"; hint: "Point context menus toward their dock icons" }
        ToggleRow { source: section.menu; base: section.baseMenuRows; channel: section.channel
            key: "media_controls"; label: "Media controls"; hint: "MPRIS playback actions when an app is playing" }
        ToggleRow { source: section.menu; base: section.baseMenuRows; channel: section.channel
            key: "places_and_devices"; label: "Places and devices"; hint: "File-manager locations and mounted drives" }
    }

    GroupBlock {
        width: section.width
        title: "Per-app Recent Files"
        note: Rules.rulesCount(section.overrides) + " rules"
        footnote: "Per-app rules override the global Recent Files switch."

        // .field-row: two equal fields and the button, 8 px apart, 9/14 padding
        Item {
            width: parent.width
            height: 9 + 24 + 9
            readonly property real fieldWidth: (width - 28 - add.width - 16) / 2
            TextField {
                id: searchField
                x: 14
                y: 9
                width: parent.fieldWidth
                search: true
                placeholder: "Search apps"
            }
            TextField {
                id: idField
                x: 14 + parent.fieldWidth + 8
                y: 9
                width: parent.fieldWidth
                placeholder: "Add desktop app id"
                onAccepted: section.addCustomRule()
            }
            PushButton {
                id: add
                x: parent.width - 14 - width
                y: 9
                text: "Add"
                onClicked: section.addCustomRule()
            }
        }

        Repeater {
            model: section.ruleIds
            AppRuleRow {
                required property int index
                required property string modelData
                application: section.applications[index] || ({ app_id: modelData, name: modelData, icon: null })
                visible: Rules.matches(application, section.search)
                mode: Rules.overrideMode(section.overrides, modelData)
                changed: Rules.override(section.overrides, modelData) !== Rules.override(section.baseOverrides, modelData)
                options: Rules.MODE_OPTIONS
                onChosen: mode => section.overrideChosen(modelData, Rules.modeEnabled(mode))
            }
        }

        // .rules-empty: 42 px with its hairline (border-box)
        Item {
            visible: !section.anyMatch
            width: parent.width
            height: Style.rowMinHeight
            Rectangle {
                width: parent.width
                height: 1
                color: Style.hairline
            }
            UiText {
                anchors.horizontalCenter: parent.horizontalCenter
                y: 1 + (Style.rowMinHeight - 1 - height) / 2
                text: "No matching applications"
                color: Style.inkLo
                font.pixelSize: 12
                elide: Text.ElideNone
            }
        }
    }
}
