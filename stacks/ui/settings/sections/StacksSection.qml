import QtQuick
import "../controls"
import "../lib/settings-baseline.mjs" as Baseline
import "../lib/stack-settings.mjs" as Stacks

// Stacks (StacksSection.svelte, docs/stacks-settings.md): the Grid's
// selection and glass, photo frames, video previews, the Fan's curve, new
// folder pins and the preview cache, on the stacks channel. Each group's
// reset asks the host to restore that target.
Column {
    id: section

    // empty until the window's bindings land (they evaluate after ours)
    property var stacks: ({ grid: {}, thumbnails: {}, video: {}, fan: {}, new_pins: {}, cache: {} })
    property var base: ({ grid: {}, thumbnails: {}, video: {}, fan: {}, new_pins: {}, cache: {} })
    property var basePlate: ({})
    property var channel

    readonly property var grid: stacks.grid || {}
    readonly property var baseGrid: base.grid || {}
    readonly property bool matching: Stacks.matchesPlate(grid)
    readonly property var glassBase: Stacks.gridGlassBaseline(base, basePlate) || {}
    readonly property var thumbnails: stacks.thumbnails || {}
    readonly property var baseThumbnails: base.thumbnails || {}
    readonly property var video: stacks.video || {}
    readonly property var baseVideo: base.video || {}
    readonly property var fan: stacks.fan || {}
    readonly property var baseFan: base.fan || {}
    readonly property var newPins: stacks.new_pins || {}
    readonly property var baseNewPins: base.new_pins || {}
    readonly property var cache: stacks.cache || {}
    readonly property var baseCache: base.cache || {}

    spacing: 22

    GroupBlock {
        id: gridGroup
        width: section.width
        title: "Grid"
        resettable: !Baseline.settingsEqual(section.grid, section.baseGrid)
        resetTip: resettable ? "Restore Grid baseline" : "Grid matches the preset baseline"
        onReset: section.channel.reset({ target: "grid" })
        footnote: "Stacks pick up changes the next time they open. Turning off Match dock plate starts from the plate's current glass."
        PopupRow { source: section.grid; base: section.baseGrid; channel: section.channel; path: ["grid"]
            key: "selection"; label: "Selection color"; hint: "Fill behind selected files and search text"
            options: Stacks.SELECTION_OPTIONS }
        ColorRow { visible: section.grid.selection === "custom"
            source: section.grid; base: section.baseGrid; channel: section.channel; path: ["grid"]
            key: "selection_color"; label: "Custom color"; hint: "Color of the selection fill" }
        SliderRow { visible: section.grid.selection === "custom"
            source: section.grid; base: section.baseGrid; channel: section.channel; path: ["grid"]
            key: "selection_opacity"; label: "Custom opacity"; hint: "Strength of the selection fill"
            min: 0.05; max: 1; step: 0.01 }
        // on while the Grid has no glass of its own; the host keys it match_plate
        ToggleRow { current: section.matching; baseValue: Stacks.matchesPlate(section.baseGrid)
            channel: section.channel; path: ["grid"]
            key: "match_plate"; label: "Match dock plate"; hint: "Give the Grid panel the dock plate's glass" }
        PlateRows {
            id: gridGlass
            visible: !section.matching
            // Matching drops the own copy. Its hidden rows must not commit
            // an old draft into a fresh copy if matching is turned off again.
            onVisibleChanged: if (!visible) gridGroup.cancelEdits(gridGlass)
            plate: section.grid.glass || {}
            base: section.glassBase
            channel: section.channel
            path: ["grid", "glass"]
            subject: "Grid panel"
            group: "Grid panel"
            outlineHint: "Outline drawn around the Grid panel"
            outlinePhotos: true
            blurRadius: false
        }
    }

    GroupBlock {
        width: section.width
        title: "Thumbnails"
        resettable: !Baseline.settingsEqual(section.thumbnails, section.baseThumbnails)
        resetTip: resettable ? "Restore thumbnails baseline" : "Thumbnails match the preset baseline"
        onReset: section.channel.reset({ target: "thumbnails" })
        footnote: "Frames and rounding apply to photos; videos keep their filmstrip."
        SliderRow { source: section.thumbnails; base: section.baseThumbnails; channel: section.channel; path: ["thumbnails"]
            key: "frame_width"; label: "Frame width"; hint: "Border around photo previews"; min: 0; max: 6; step: 0.5; unit: "px" }
        ColorRow { source: section.thumbnails; base: section.baseThumbnails; channel: section.channel; path: ["thumbnails"]
            key: "frame_color"; label: "Frame color"; hint: "Color of the photo border" }
        SliderRow { source: section.thumbnails; base: section.baseThumbnails; channel: section.channel; path: ["thumbnails"]
            key: "frame_opacity"; label: "Frame opacity"; hint: "Strength of the photo border"; min: 0; max: 1; step: 0.01 }
        SliderRow { source: section.thumbnails; base: section.baseThumbnails; channel: section.channel; path: ["thumbnails"]
            key: "corner_radius"; label: "Corner radius"; hint: "Rounding of photo previews"; min: 0; max: 16; step: 0.5; unit: "px" }
        ToggleRow { source: section.thumbnails; base: section.baseThumbnails; channel: section.channel; path: ["thumbnails"]
            key: "shadow"; label: "Drop shadow"; hint: "Shadow beneath photo and video previews" }
    }

    GroupBlock {
        width: section.width
        title: "Video previews"
        resettable: !Baseline.settingsEqual(section.video, section.baseVideo)
        resetTip: resettable ? "Restore video previews baseline" : "Video previews match the preset baseline"
        onReset: section.channel.reset({ target: "video" })
        footnote: "Video frames need FFmpeg. With video previews off, videos show their file icon."
        ToggleRow { source: section.video; base: section.baseVideo; channel: section.channel; path: ["video"]
            key: "enabled"; label: "Video previews"; hint: "Show a frame from each video" }
        // the pop-up names no limit 'none'; the host stores null
        PopupRow { visible: !!section.video.enabled
            current: Stacks.videoLimitKey(section.video.max_source_mb)
            baseValue: Stacks.videoLimitKey(section.baseVideo.max_source_mb)
            label: "Size limit"; hint: "Larger videos keep their icon"
            options: Stacks.videoLimitOptions(section.video.max_source_mb)
            onCommit: value => section.channel.commit("video", "max_source_mb", Stacks.videoLimitValue(value)) }
    }

    GroupBlock {
        width: section.width
        title: "Fan"
        resettable: section.fan.bend !== section.baseFan.bend
        resetTip: resettable ? "Restore Fan baseline" : "Fan matches the preset baseline"
        onReset: section.channel.reset({ target: "fan" })
        footnote: "A stronger curve tilts the upper rows more and makes the Fan a little wider and taller."
        SliderRow { source: section.fan; base: section.baseFan; channel: section.channel; path: ["fan"]
            key: "bend"; label: "Curve"; hint: "How far the top of the Fan leans right"; min: 0; max: 150; unit: "px" }
    }

    GroupBlock {
        width: section.width
        title: "New folders"
        resettable: !Baseline.settingsEqual(section.newPins, section.baseNewPins)
        resetTip: resettable ? "Restore new folder baseline" : "New folders match the preset baseline"
        onReset: section.channel.reset({ target: "new_pins" })
        footnote: "A folder's own Sort by, View as and Maximum items, in its menu, take precedence. A Fan also shows no more items than fit on screen."
        PopupRow { source: section.newPins; base: section.baseNewPins; channel: section.channel; path: ["new_pins"]
            key: "view"; label: "Opens as"; hint: "View for folders you pin from now on"; options: Stacks.VIEW_OPTIONS }
        PopupRow { source: section.newPins; base: section.baseNewPins; channel: section.channel; path: ["new_pins"]
            key: "sort"; label: "Sorted by"; hint: "Order for folders you pin from now on"; options: Stacks.SORT_OPTIONS }
        SliderRow { source: section.newPins; base: section.baseNewPins; channel: section.channel; path: ["new_pins"]
            key: "fan_limit"; label: "Fan items"; hint: "What Default means for a Fan"; min: 1; max: 50 }
        SliderRow { source: section.newPins; base: section.baseNewPins; channel: section.channel; path: ["new_pins"]
            key: "grid_limit"; label: "Grid items"; hint: "What Default means for a Grid"; min: 1; max: 50 }
    }

    GroupBlock {
        width: section.width
        title: "Preview cache"
        resettable: section.cache.preview_mib !== section.baseCache.preview_mib
        resetTip: resettable ? "Restore preview cache baseline" : "Preview cache matches the preset baseline"
        onReset: section.channel.reset({ target: "cache" })
        footnote: "A larger cache reopens more folders without making previews again, but takes longer to tidy after each opening, off screen: about 9 ms per 1,000 previews kept."
        PopupRow { source: section.cache; base: section.baseCache; channel: section.channel; path: ["cache"]
            key: "preview_mib"; label: "Cache size"
            hint: "Keeps about " + Stacks.groupedCount(Stacks.cachedPreviews(section.cache.preview_mib)) + " previews across folders"
            options: Stacks.cacheSizeOptions(section.cache.preview_mib) }
    }
}
