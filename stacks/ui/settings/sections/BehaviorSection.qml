import QtQuick
import "../controls"
import "../lib/settings-baseline.mjs" as Baseline

// Behavior (BehaviorSection.svelte): the visibility policy, dock style and
// launch feedback, window filtering, and hover/popup timing.
Column {
    id: section

    // empty until the window's bindings land (they evaluate after ours)
    property var behavior: ({ visibility: {} })
    property var base: ({ visibility: {} })
    property var channel
    property string dockMode
    property string baselineDockMode
    // the page's `dockmode` message, not a channel
    signal dockModeChosen(string mode)

    readonly property var visibility: behavior.visibility || {}
    readonly property var baseVisibility: base.visibility || {}
    readonly property bool hides: visibility.mode === "auto_hide" || visibility.mode === "dodge_windows"
    readonly property bool visibilityChanged: !Baseline.settingsEqual(visibility, baseVisibility)
    readonly property bool dockChanged: behavior.launch_animation !== base.launch_animation
        || dockMode !== baselineDockMode
    readonly property bool windowsChanged: behavior.current_desktop_only !== base.current_desktop_only
    readonly property var timingFields: ["hover_delay_ms", "thumbnail_dwell_ms", "thumbnail_grace_ms"]
    readonly property bool timingChanged: timingFields.some(f => behavior[f] !== base[f])

    // The visibility rows preview and commit the whole object with their
    // field replaced, as the page did ({...visibility, [field]: value}).
    function withVisibility(field, value) {
        const next = Object.assign({}, visibility);
        next[field] = value;
        return next;
    }
    readonly property var visibilityChannel: ({
        preview: (field, value) => section.channel.preview("visibility", section.withVisibility(field, value)),
        commit: (field, value) => section.channel.commit("visibility", section.withVisibility(field, value)),
    })

    spacing: 22

    GroupBlock {
        width: section.width
        title: "Visibility"
        resettable: section.visibilityChanged
        resetTip: resettable ? "Restore visibility baseline" : "Visibility matches the preset baseline"
        onReset: section.channel.commitPatch({ visibility: Object.assign({}, section.baseVisibility) })
        footnote: "Always visible reserves workspace. The other modes let windows use the full screen."
        PopupRow { source: section.visibility; base: section.baseVisibility; channel: section.visibilityChannel
            key: "mode"; label: "Behavior mode"; hint: "How the dock shares the screen with windows"
            options: [
                { value: "always_visible", label: "Always visible" },
                { value: "on_top", label: "Windows go below" },
                { value: "dodge_windows", label: "Dodge windows" },
                { value: "auto_hide", label: "Auto hide" },
            ] }
        ToggleRow { visible: section.hides
            source: section.visibility; base: section.baseVisibility; channel: section.visibilityChannel
            key: "edge_span_dynamic"; label: "Match dock width"; hint: "Reveal target follows the dock's current width" }
        SliderRow { visible: section.hides && !section.visibility.edge_span_dynamic
            source: section.visibility; base: section.baseVisibility; channel: section.visibilityChannel
            key: "edge_span_px"; label: "Edge span"; hint: "Width of the centered reveal target"
            min: 64; max: 3840; step: 16; unit: "px" }
        SliderRow { visible: section.hides
            source: section.visibility; base: section.baseVisibility; channel: section.visibilityChannel
            key: "edge_sensitivity_px"; label: "Edge sensitivity"; hint: "Reveal target depth above the screen edge"
            min: 1; max: 64; unit: "px" }
        SliderRow { visible: section.hides
            source: section.visibility; base: section.baseVisibility; channel: section.visibilityChannel
            key: "reveal_delay_ms"; label: "Reveal delay"; hint: "Time held at the edge before showing"
            min: 0; max: 2000; step: 25; unit: "ms" }
        SliderRow { visible: section.hides
            source: section.visibility; base: section.baseVisibility; channel: section.visibilityChannel
            key: "hide_delay_ms"; label: "Hide delay"; hint: "Grace period after leaving the dock"
            min: 0; max: 5000; step: 25; unit: "ms" }
        SliderRow { visible: section.hides && section.visibility.mode === "dodge_windows"
            source: section.visibility; base: section.baseVisibility; channel: section.visibilityChannel
            key: "dodge_gap_px"; label: "Dodge clearance"; hint: "Extra gap kept clear around the dock"
            min: 0; max: 64; unit: "px" }
        SliderRow { visible: section.hides
            source: section.visibility; base: section.baseVisibility; channel: section.visibilityChannel
            key: "animation_ms"; label: "Slide duration"; hint: "Time taken to reveal or hide"
            min: 0; max: 1000; step: 10; unit: "ms" }
        ToggleRow { visible: section.hides
            source: section.visibility; base: section.baseVisibility; channel: section.visibilityChannel
            key: "settings_reveal"; label: "Show while tuning"; hint: "Keep the dock revealed while this window is open" }
    }

    GroupBlock {
        width: section.width
        title: "Dock"
        resettable: section.dockChanged
        resetTip: resettable ? "Restore dock baseline" : "Dock matches the preset baseline"
        onReset: {
            if (section.behavior.launch_animation !== section.base.launch_animation)
                section.channel.commitPatch({ launch_animation: section.base.launch_animation });
            if (section.dockMode !== section.baselineDockMode) section.dockModeChosen(section.baselineDockMode);
        }
        footnote: "Floating keeps a detached plate above the screen edge; Docked sits flush against it."
        PopupRow { current: section.dockMode; baseValue: section.baselineDockMode
            label: "Dock style"; hint: "Relationship to the bottom edge"
            options: [{ value: "floating", label: "Floating" }, { value: "docked", label: "Docked" }]
            onCommit: mode => section.dockModeChosen(mode) }
        PopupRow { source: section.behavior; base: section.base; channel: section.channel
            key: "launch_animation"; label: "Launch animation"; hint: "Feedback while an application starts"
            options: [{ value: "a", label: "Bounce" }, { value: "c", label: "Elastic" }, { value: "m", label: "macOS" }] }
    }

    GroupBlock {
        width: section.width
        title: "Windows"
        resettable: section.windowsChanged
        resetTip: resettable ? "Restore windows baseline" : "Windows matches the preset baseline"
        onReset: section.channel.commitPatch({ current_desktop_only: section.base.current_desktop_only })
        footnote: "Pinned apps keep their place. Windows on other desktops leave the dock until you switch back."
        ToggleRow { source: section.behavior; base: section.base; channel: section.channel
            key: "current_desktop_only"; label: "Current desktop only"
            hint: "Show only windows on the active virtual desktop" }
    }

    GroupBlock {
        width: section.width
        title: "Timing"
        resettable: section.timingChanged
        resetTip: resettable ? "Restore timing baseline" : "Timing matches the preset baseline"
        onReset: {
            const patch = {};
            section.timingFields.forEach(f => patch[f] = section.base[f]);
            section.channel.commitPatch(patch);
        }
        footnote: "Timing changes apply immediately, without restarting the dock."
        SliderRow { source: section.behavior; base: section.base; channel: section.channel
            key: "hover_delay_ms"; label: "Hover intent"; hint: "Delay before magnification begins"
            min: 0; max: 500; step: 10; unit: "ms" }
        SliderRow { source: section.behavior; base: section.base; channel: section.channel
            key: "thumbnail_dwell_ms"; label: "Preview dwell"; hint: "Wait before window previews open"
            min: 0; max: 1500; step: 25; unit: "ms" }
        SliderRow { source: section.behavior; base: section.base; channel: section.channel
            key: "thumbnail_grace_ms"; label: "Popup grace"; hint: "Time allowed to reach the preview"
            min: 0; max: 1000; step: 25; unit: "ms" }
    }
}
