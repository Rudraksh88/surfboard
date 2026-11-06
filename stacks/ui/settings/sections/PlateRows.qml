import QtQuick
import "../controls"

// The plate's glass rows (PlateRows.svelte): Appearance → Dock plate, the
// Grid's own glass under Stacks and the thumbnail popup's under Window
// previews. The caller gives the channel path.
Column {
    id: rows

    property var plate: ({})
    property var base: ({})
    property var channel
    property var path: []
    property string subject: "plate"
    property string group: "Dock plate"
    property string outlineHint: "Outline drawn around the dock plate"
    property bool outlinePhotos: false
    property bool blurRadius: true
    // The thumbnail popup keeps its corner radius outside its glass.
    property bool radiusRow: true
    // a hairline above the first row when rows come before these
    readonly property bool continues: parent && parent.visibleChildren[0] !== rows

    readonly property bool dual: plate.outline_style === "dual"

    width: parent ? parent.width : 0

    ColorRow { source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "background_color"; label: "Background color"; hint: "Tint of the frosted " + rows.subject }
    SliderRow { source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "background_opacity"; label: "Background opacity"; hint: "Strength of the " + rows.subject + " tint"
        min: 0; max: 1; step: 0.01 }
    OutlineStyleRow { source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        hint: rows.outlineHint; photos: rows.outlinePhotos }
    ColorRow { visible: rows.dual; source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "outer_outline_color"; label: "Outer outline"; hint: "Dark edge around the " + rows.subject }
    ColorRow { visible: rows.dual; source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "inner_outline_color"; label: "Inner outline"; hint: "Light inset edge inside the " + rows.subject }
    SliderRow { visible: !rows.dual; source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "glass_deep_depth"; label: "Soft glow reach"; hint: "How far the broad highlight extends inward"
        min: 0; max: 64; step: 0.1; unit: "px" }
    SliderRow { visible: !rows.dual; source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "glass_deep_light"; label: "Soft glow intensity"; hint: "Brightness of the broad highlight"
        min: 0; max: 1; step: 0.001 }
    SliderRow { visible: !rows.dual; source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "glass_rim_depth"; label: "Sharp rim reach"; hint: "How far the crisp highlight extends inward"
        min: 0; max: 12; step: 0.1; unit: "px" }
    SliderRow { visible: !rows.dual; source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "glass_rim_light"; label: "Sharp rim intensity"; hint: "Brightness of the crisp highlight"
        min: 0; max: 1; step: 0.001 }
    SliderRow { visible: !rows.dual; source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "glass_outer_width"; label: "Outer edge width"; hint: "Thickness of the dark boundary ring"
        min: 0.25; max: 3; step: 0.05; unit: "px" }
    SliderRow { visible: !rows.dual; source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "glass_outer_opacity"; label: "Outer edge opacity"; hint: "Strength of the dark boundary ring"
        min: 0; max: 1; step: 0.01 }
    ToggleRow { visible: !rows.dual; source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "glass_outer_plus_darker"; label: "Side emphasis"; hint: "Darker sides, softer top and bottom" }
    SliderRow { visible: !rows.dual && rows.plate.glass_outer_plus_darker === true; source: rows.plate; base: rows.base
        channel: rows.channel; path: rows.path
        key: "glass_outer_center_strength"; label: "Top & bottom"; hint: "Strength relative to the sides"
        min: 0; max: 1; step: 0.01 }
    SliderRow { visible: !rows.dual && rows.plate.glass_outer_plus_darker === true; source: rows.plate; base: rows.base
        channel: rows.channel; path: rows.path
        key: "glass_outer_corner_reach"; label: "Corner reach"; hint: "How far the darker sides wrap"
        min: 0; max: 1; step: 0.01 }
    SliderRow { visible: rows.radiusRow; source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "radius"; label: "Corner radius"; hint: "Rounding of the " + rows.subject
        min: 1; max: 64; step: 0.5; unit: "px" }
    SliderRow { visible: rows.blurRadius; source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "blur_radius"; label: "Blur radius"; hint: "Compositor edge compensation"
        min: 1; max: 64; step: 0.5; unit: "px" }
    SliderRow { source: rows.plate; base: rows.base; channel: rows.channel; path: rows.path
        key: "k"; label: "Squircle character"; hint: "Cubic corner handle K"
        min: 0.5523; max: 0.95; step: 0.005 }
}
