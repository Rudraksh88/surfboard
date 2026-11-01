import QtQuick
import "../controls"
import "../lib/settings-baseline.mjs" as Baseline

// Appearance (AppearanceSection.svelte): the dock plate, icon shadows,
// counter badges and the tooltip, each group with its own reset.
Column {
    id: section

    // empty until the window's bindings land (they evaluate after ours)
    property var surface: ({ plate: {}, tooltip: {}, icon_shadow: {}, counter_badge: {} })
    property var base: ({ plate: {}, tooltip: {}, icon_shadow: {}, counter_badge: {} })
    property var channel
    property var behavior: ({})
    property var behaviorBaseline: ({})
    property var behaviorChannel

    readonly property var plate: surface.plate
    readonly property var tooltip: surface.tooltip
    readonly property var iconShadow: surface.icon_shadow
    readonly property var badge: surface.counter_badge
    readonly property bool tooltipBehaviorChanged: behavior.tooltip_enabled !== behaviorBaseline.tooltip_enabled
        || behavior.tooltip_offset_px !== behaviorBaseline.tooltip_offset_px
    readonly property bool glass: tooltip.outline_style === "glass"
    readonly property bool dualTooltip: tooltip.outline_style === "dual"

    spacing: 22

    GroupBlock {
        width: section.width
        title: "Dock plate"
        resettable: !Baseline.settingsEqual(section.plate, section.base.plate)
        resetTip: resettable ? "Restore dock plate baseline" : "Plate matches the preset baseline"
        onReset: section.channel.reset({ target: "plate" })
        footnote: "The squircle glass behind the icon row. Changes preview on the real dock immediately and save automatically."
        PlateRows {
            plate: section.plate
            base: section.base.plate
            channel: section.channel
            path: ["plate"]
        }
    }

    GroupBlock {
        width: section.width
        title: "Icon shadows"
        resettable: !Baseline.settingsEqual(section.iconShadow, section.base.icon_shadow)
        resetTip: resettable ? "Restore icon shadow baseline" : "Icon shadows match the preset baseline"
        onReset: section.channel.reset({ target: "iconshadow" })
        ToggleRow { source: section.iconShadow; base: section.base.icon_shadow; channel: section.channel; path: ["icon_shadow"]
            key: "enabled"; label: "Icon shadows"; hint: "Add depth beneath application icons" }
        ColorRow { source: section.iconShadow; base: section.base.icon_shadow; channel: section.channel; path: ["icon_shadow"]
            key: "color"; label: "Shadow color"; hint: "Shared tint for both shadow layers" }
        SliderRow { source: section.iconShadow; base: section.base.icon_shadow; channel: section.channel; path: ["icon_shadow"]
            key: "key_offset_y"; label: "Key offset"; hint: "Vertical position of the main shadow"; min: -16; max: 24; unit: "px" }
        SliderRow { source: section.iconShadow; base: section.base.icon_shadow; channel: section.channel; path: ["icon_shadow"]
            key: "key_blur"; label: "Key blur"; hint: "Softness of the main shadow"; min: 0; max: 32; unit: "px" }
        SliderRow { source: section.iconShadow; base: section.base.icon_shadow; channel: section.channel; path: ["icon_shadow"]
            key: "key_opacity"; label: "Key opacity"; hint: "Strength of the main shadow"; min: 0; max: 1; step: 0.01 }
        SliderRow { source: section.iconShadow; base: section.base.icon_shadow; channel: section.channel; path: ["icon_shadow"]
            key: "ambient_offset_y"; label: "Ambient offset"; hint: "Vertical position of the close shadow"; min: -16; max: 24; unit: "px" }
        SliderRow { source: section.iconShadow; base: section.base.icon_shadow; channel: section.channel; path: ["icon_shadow"]
            key: "ambient_blur"; label: "Ambient blur"; hint: "Softness of the close shadow"; min: 0; max: 32; unit: "px" }
        SliderRow { source: section.iconShadow; base: section.base.icon_shadow; channel: section.channel; path: ["icon_shadow"]
            key: "ambient_opacity"; label: "Ambient opacity"; hint: "Strength of the close shadow"; min: 0; max: 1; step: 0.01 }
    }

    GroupBlock {
        width: section.width
        title: "Counter badges"
        resettable: !Baseline.settingsEqual(section.badge, section.base.counter_badge)
        resetTip: resettable ? "Restore counter badge baseline" : "Counter badges match the preset baseline"
        onReset: section.channel.reset({ target: "counterbadge" })
        footnote: "Badges magnify with their icon using the same animation frame and scale."
        ToggleRow { source: section.badge; base: section.base.counter_badge; channel: section.channel; path: ["counter_badge"]
            key: "enabled"; label: "Show badges"; hint: "Mark icons with multiple open windows" }
        PopupRow { visible: section.badge.enabled
            source: section.badge; base: section.base.counter_badge; channel: section.channel; path: ["counter_badge"]
            key: "label"; label: "Badge label"; hint: "None keeps the badge without text"
            options: [{ value: "count", label: "Count" }, { value: "asterisk", label: "Asterisk (*)" }, { value: "none", label: "None" }] }
        SliderRow { visible: section.badge.enabled
            source: section.badge; base: section.base.counter_badge; channel: section.channel; path: ["counter_badge"]
            key: "size"; label: "Badge size"; hint: "Minimum diameter of the badge"; min: 16; max: 36; unit: "px" }
        SliderRow { visible: section.badge.enabled && section.badge.label === "asterisk"
            source: section.badge; base: section.base.counter_badge; channel: section.channel; path: ["counter_badge"]
            key: "asterisk_size"; label: "Asterisk size"; hint: "SVG size inside the circular badge"
            min: 6; max: section.badge.size - 4; unit: "px" }
        // the host caps the type at the pill it must fit inside
        SliderRow { visible: section.badge.enabled && section.badge.label === "count"
            source: section.badge; base: section.base.counter_badge; channel: section.channel; path: ["counter_badge"]
            key: "font_size"; label: "Text size"; hint: "Size of the badge label"
            min: 9; max: Math.min(18, Math.max(9, section.badge.size - 4)); unit: "px" }
        ColorRow { visible: section.badge.enabled
            source: section.badge; base: section.base.counter_badge; channel: section.channel; path: ["counter_badge"]
            key: "background_color"; label: "Background color"; hint: "Fill inside the badge" }
        ColorRow { visible: section.badge.enabled && section.badge.label !== "none"
            source: section.badge; base: section.base.counter_badge; channel: section.channel; path: ["counter_badge"]
            key: "text_color"; label: "Text color"; hint: "Color of the badge label" }
        ColorRow { visible: section.badge.enabled
            source: section.badge; base: section.base.counter_badge; channel: section.channel; path: ["counter_badge"]
            key: "outline_color"; label: "Outline color"; hint: "Edge around the badge" }
    }

    GroupBlock {
        width: section.width
        title: "Tooltip"
        resettable: !Baseline.settingsEqual(section.tooltip, section.base.tooltip) || section.tooltipBehaviorChanged
        resetTip: resettable ? "Restore tooltip baseline" : "Tooltip matches the preset baseline"
        onReset: {
            section.channel.reset({ target: "tooltip" });
            if (section.tooltipBehaviorChanged) {
                section.behaviorChannel.commitPatch({
                    tooltip_enabled: section.behaviorBaseline.tooltip_enabled,
                    tooltip_offset_px: section.behaviorBaseline.tooltip_offset_px,
                });
            }
        }
        footnote: "The pointed label shown above hovered dock icons. Its Dual / Glass style and tuning are independent from the dock plate."
        ToggleRow { source: section.behavior; base: section.behaviorBaseline; channel: section.behaviorChannel
            key: "tooltip_enabled"; label: "Show tooltips"; hint: "Name labels above hovered icons" }
        SliderRow { visible: section.behavior.tooltip_enabled
            source: section.behavior; base: section.behaviorBaseline; channel: section.behaviorChannel
            key: "tooltip_offset_px"; label: "Vertical offset"; hint: "Distance above the icons"; min: -16; max: 48; unit: "px" }
        ColorRow { source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "background_color"; label: "Background color"; hint: "Tint of the frosted tooltip" }
        SliderRow { source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "background_opacity"; label: "Background opacity"; hint: "Strength of the tooltip tint"; min: 0; max: 1; step: 0.01 }
        OutlineStyleRow { source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            hint: "Outline drawn around the tooltip"; photos: true }
        ColorRow { visible: section.dualTooltip
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "outer_outline_color"; label: "Outer outline"; hint: "Dark edge around the tooltip" }
        ColorRow { visible: section.dualTooltip
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "inner_outline_color"; label: "Inner outline"; hint: "Light inset edge inside the tooltip" }
        SliderRow { visible: !section.dualTooltip
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "glass_deep_depth"; label: "Soft glow reach"; hint: "How far the broad tooltip highlight extends inward"
            min: 0; max: 64; step: 0.1; unit: "px" }
        SliderRow { visible: !section.dualTooltip
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "glass_deep_light"; label: "Soft glow intensity"; hint: "Brightness of the broad tooltip highlight"
            min: 0; max: 1; step: 0.001 }
        SliderRow { visible: !section.dualTooltip
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "glass_rim_depth"; label: "Sharp rim reach"; hint: "How far the crisp tooltip highlight extends inward"
            min: 0; max: 12; step: 0.1; unit: "px" }
        SliderRow { visible: !section.dualTooltip
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "glass_rim_light"; label: "Sharp rim intensity"; hint: "Brightness of the crisp tooltip highlight"
            min: 0; max: 1; step: 0.001 }
        SliderRow { visible: !section.dualTooltip
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "glass_outer_width"; label: "Outer edge width"; hint: "Thickness of the tooltip's dark boundary"
            min: 0.25; max: 3; step: 0.05; unit: "px" }
        SliderRow { visible: !section.dualTooltip
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "glass_outer_opacity"; label: "Outer edge opacity"; hint: "Strength of the tooltip's dark boundary"
            min: 0; max: 1; step: 0.01 }
        ToggleRow { visible: !section.dualTooltip
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "glass_outer_plus_darker"; label: "Side emphasis"; hint: "Darker sides, softer top and bottom" }
        SliderRow { visible: !section.dualTooltip && section.tooltip.glass_outer_plus_darker
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "glass_outer_center_strength"; label: "Top & bottom"; hint: "Strength relative to the sides"
            min: 0; max: 1; step: 0.01 }
        SliderRow { visible: !section.dualTooltip && section.tooltip.glass_outer_plus_darker
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "glass_outer_corner_reach"; label: "Corner reach"; hint: "How far the darker sides wrap"
            min: 0; max: 1; step: 0.01 }
        SliderRow { source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "padding_x"; label: "Horizontal padding"; hint: "Space beside the tooltip label"; min: 0; max: 48; unit: "px" }
        SliderRow { source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "padding_y"; label: "Vertical padding"; hint: "Space above and below the label"; min: 0; max: 24; unit: "px" }
        SliderRow { visible: section.glass
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "glass_radius"; label: "Body radius"; hint: "Corner radius of the squircle label body"
            min: 0.5; max: 32; step: 0.5; unit: "px" }
        SliderRow { visible: section.glass
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "k"; label: "Squircle character"; hint: "Cubic corner handle K for the Glass body"
            min: 0.5523; max: 0.95; step: 0.005 }
        SliderRow { visible: !section.glass
            source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "radius"; label: "Body radius"; hint: "Rounded label body"; min: 0.5; max: 32; step: 0.5; unit: "px" }
        SliderRow { source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "arrow_height"; label: "Arrow height"; hint: "Tip projection below body; zero hides the arrow"
            min: 0; max: 32; step: 0.5; unit: "px" }
        SliderRow { source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "arrow_half"; label: "Arrow half-width"; hint: "Half of the arrow base"; min: 0.5; max: 32; step: 0.1; unit: "px" }
        SliderRow { source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "shoulder"; label: "Shoulder rounding"; hint: "Body transition; shares the arrow flank with tip rounding"
            min: 0; max: 32; step: 0.1; unit: "px" }
        SliderRow { source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "tip_radius"; label: "Tip rounding"; hint: "Tip curve; shares the arrow flank with shoulder rounding"
            min: 0; max: 32; step: 0.1; unit: "px" }
        SliderRow { source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "inset"; label: "Blur inset"; hint: "Mask alignment compensation"; min: 0; max: 8; step: 0.1; unit: "px" }
        SliderRow { source: section.tooltip; base: section.base.tooltip; channel: section.channel; path: ["tooltip"]
            key: "feather"; label: "Edge feather"; hint: "Antialiased edge coverage"; min: 0.25; max: 4; step: 0.05 }
    }
}
