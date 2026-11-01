import QtQuick
import "../controls"

// Layout (LayoutSection.svelte): icon geometry, plate padding and screen
// placement on the layout channel. A group's reset commits its fields'
// baseline values as one patch (not a reset command).
Column {
    id: section

    // empty until the window's bindings land (they evaluate after ours)
    property var layout: ({})
    property var base: ({})
    property var channel

    readonly property var iconFields: ["icon_size", "auto_fit_icons", "max_zoom", "falloff_radius", "tile_gap"]
    readonly property var paddingFields: ["side_padding", "top_padding", "bottom_padding", "indicator_size", "indicator_offset"]
    readonly property var placementFields: ["floating_margin", "reserved_top_clearance"]

    function groupChanged(fields) {
        return fields.some(f => layout[f] !== base[f]);
    }
    function restoreGroup(fields) {
        const patch = {};
        fields.forEach(f => patch[f] = base[f]);
        channel.commitPatch(patch);
    }

    spacing: 22

    GroupBlock {
        width: section.width
        title: "Icons"
        resettable: section.groupChanged(section.iconFields)
        resetTip: resettable ? "Restore icon baseline" : "Icons match the preset baseline"
        onReset: section.restoreGroup(section.iconFields)
        SliderRow { source: section.layout; base: section.base; channel: section.channel
            key: "icon_size"; label: "Icon size"; hint: "Resting tile and minimize target"; min: 24; max: 96; unit: "px" }
        ToggleRow { source: section.layout; base: section.base; channel: section.channel
            key: "auto_fit_icons"; label: "Automatically resize to fit"
            hint: "Shrinks icons so a full dock stays on screen, even zoomed." }
        SliderRow { source: section.layout; base: section.base; channel: section.channel
            key: "max_zoom"; label: "Magnification"; hint: "Peak hover zoom"; min: 1; max: 2.5; step: 0.05; unit: "×" }
        SliderRow { source: section.layout; base: section.base; channel: section.channel
            key: "falloff_radius"; label: "Zoom spread"; hint: "How far the zoom reaches from the cursor"
            min: 40; max: 400; step: 5; unit: "px" }
        SliderRow { source: section.layout; base: section.base; channel: section.channel
            key: "tile_gap"; label: "Icon spacing"; hint: "Gap between resting tiles"; min: 0; max: 48; unit: "px" }
    }

    GroupBlock {
        width: section.width
        title: "Plate padding"
        resettable: section.groupChanged(section.paddingFields)
        resetTip: resettable ? "Restore padding baseline" : "Padding matches the preset baseline"
        onReset: section.restoreGroup(section.paddingFields)
        footnote: "The plate, hit region, work-area strut, popup shelves, and minimize targets all derive from these values."
        SliderRow { source: section.layout; base: section.base; channel: section.channel
            key: "side_padding"; label: "Sides"; hint: "Clearance beside the icon row"; min: 0; max: 64; unit: "px" }
        SliderRow { source: section.layout; base: section.base; channel: section.channel
            key: "top_padding"; label: "Top"; hint: "Clearance above resting icons"; min: 0; max: 64; unit: "px" }
        SliderRow { source: section.layout; base: section.base; channel: section.channel
            key: "bottom_padding"; label: "Bottom"; hint: "Indicator and lower clearance"; min: 4; max: 64; unit: "px" }
        SliderRow { source: section.layout; base: section.base; channel: section.channel
            key: "indicator_size"; label: "Indicator size"; hint: "Running dot diameter"
            min: 2; max: Math.min(12, section.layout.bottom_padding); unit: "px" }
        // the dot must fit under the bottom padding; the range can collapse to 0
        SliderRow { source: section.layout; base: section.base; channel: section.channel
            key: "indicator_offset"; label: "Indicator offset"; hint: "Running dot distance from the edge"
            min: 0; max: Math.max(0, section.layout.bottom_padding - section.layout.indicator_size); unit: "px" }
    }

    GroupBlock {
        width: section.width
        title: "Screen placement"
        resettable: section.groupChanged(section.placementFields)
        resetTip: resettable ? "Restore placement baseline" : "Placement matches the preset baseline"
        onReset: section.restoreGroup(section.placementFields)
        SliderRow { source: section.layout; base: section.base; channel: section.channel
            key: "floating_margin"; label: "Floating margin"; hint: "Gap between plate and screen edge"
            min: 0; max: 48; unit: "px" }
        SliderRow { source: section.layout; base: section.base; channel: section.channel
            key: "reserved_top_clearance"; label: "Top clearance"; hint: "Extra reserved work area"
            min: 0; max: 48; unit: "px" }
    }
}
