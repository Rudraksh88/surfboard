import QtQuick
import "../controls"

// Window previews (PreviewsSection.svelte): single-window eligibility (the
// page's `setpreviewsingle` message, not a channel), the popup's size on the
// window-preview channel, and a link to the timing rows under Behavior.
Column {
    id: section

    // empty until the window's bindings land (they evaluate after ours)
    property var previews: ({})
    property var base: ({})
    property var channel
    property bool single: false
    property bool baselineSingle: false
    signal singleChosen(bool enabled)
    signal navigate(string target)

    readonly property var sizeFields: ["thumbnail_width", "thumbnail_height", "tile_gap", "panel_padding"]
    readonly property bool sizeChanged: sizeFields.some(f => previews[f] !== base[f])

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
}
