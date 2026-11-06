import QtQuick
import "../controls"
import "../lib/settings-baseline.mjs" as Baseline
import "../lib/stack-settings.mjs" as Stacks

// Window previews (PreviewsSection.svelte): single-window eligibility (the
// page's `setpreviewsingle` message, not a channel), the popup's size and
// appearance on the window-preview channel, and a link to the timing rows
// under Behavior.
Column {
    id: section

    // empty until the window's bindings land (they evaluate after ours)
    property var previews: ({})
    property var base: ({})
    property var basePlate: ({})
    property var channel
    property bool single: false
    property bool baselineSingle: false
    signal singleChosen(bool enabled)
    signal navigate(string target)

    readonly property var sizeFields: ["thumbnail_width", "thumbnail_height", "tile_gap", "panel_padding"]
    readonly property bool sizeChanged: sizeFields.some(f => previews[f] !== base[f])
    // Popup appearance: the dock plate's glass while it has none of its own
    // (the host keys the switch match_plate, as for the Grid), and its own
    // corner radius either way.
    readonly property bool matching: Stacks.matchesPlate(previews)
    readonly property var glassBase: Stacks.popupGlassBaseline(base, basePlate) || {}
    readonly property bool appearanceChanged: previews.corner_radius !== base.corner_radius
        || !Baseline.settingsEqual(previews.glass || null, base.glass || null)

    spacing: 22

    GroupBlock {
        width: section.width
        title: "Window previews"
        resettable: section.single !== section.baselineSingle
        resetTip: resettable ? "Restore eligibility baseline" : "Eligibility matches the preset baseline"
        onReset: section.singleChosen(section.baselineSingle)
        ToggleRow { current: section.single; baseValue: section.baselineSingle
            label: "Single-window previews"; hint: "Show a popup even when an app has one window"
            onCommit: enabled => section.singleChosen(enabled) }
    }

    GroupBlock {
        width: section.width
        title: "Popup size"
        resettable: section.sizeChanged
        resetTip: resettable ? "Restore popup size baseline" : "Popup size matches the preset baseline"
        onReset: {
            const patch = {};
            section.sizeFields.forEach(f => patch[f] = section.base[f]);
            section.channel.commitPatch(patch);
        }
        footnote: "Open previews resize in place; new popups inherit the same values."
        SliderRow { source: section.previews; base: section.base; channel: section.channel
            key: "thumbnail_width"; label: "Thumbnail width"; hint: "Width of each captured window"
            min: 180; max: 420; unit: "px" }
        SliderRow { source: section.previews; base: section.base; channel: section.channel
            key: "thumbnail_height"; label: "Thumbnail height"; hint: "Height of each captured window"
            min: 100; max: 280; unit: "px" }
        SliderRow { source: section.previews; base: section.base; channel: section.channel
            key: "tile_gap"; label: "Tile spacing"; hint: "Gap between window previews"; min: 0; max: 40; unit: "px" }
        SliderRow { source: section.previews; base: section.base; channel: section.channel
            key: "panel_padding"; label: "Panel padding"; hint: "Clearance around the popup content"
            min: 4; max: 32; unit: "px" }
        LinkRow { label: "Popup timing…"; hint: "Dwell and grace are set under Behavior"
            onActivated: section.navigate("behavior") }
    }

    GroupBlock {
        id: appearanceGroup
        width: section.width
        title: "Popup appearance"
        resettable: section.appearanceChanged
        resetTip: resettable ? "Restore popup appearance baseline" : "Popup appearance matches the preset baseline"
        onReset: section.channel.reset({ target: "appearance" })
        footnote: "Open previews repaint in place. Turning off Match dock plate starts from the plate's current glass."
        SliderRow { source: section.previews; base: section.base; channel: section.channel
            key: "corner_radius"; label: "Corner radius"; hint: "Rounding of the popup"
            min: 1; max: 32; step: 0.5; unit: "px" }
        ToggleRow { current: section.matching; baseValue: Stacks.matchesPlate(section.base)
            channel: section.channel
            key: "match_plate"; label: "Match dock plate"; hint: "Give the popup the dock plate's glass" }
        PlateRows {
            id: popupGlass
            visible: !section.matching
            // Matching drops the own copy. Its hidden rows must not commit
            // an old draft into a fresh copy if matching is turned off again.
            onVisibleChanged: if (!visible) appearanceGroup.cancelEdits(popupGlass)
            plate: section.previews.glass || {}
            base: section.glassBase
            channel: section.channel
            path: ["glass"]
            subject: "popup"
            group: "Popup"
            outlineHint: "Outline drawn around the popup"
            blurRadius: false
            radiusRow: false
        }
    }
}
