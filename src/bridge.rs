//! Dock surface -> host command protocol (the QML dock's messages, src/dock_qml.rs).

use std::collections::HashMap;

use wayland_client::{Connection, Proxy};
use wayland_protocols_plasma::plasma_window_management::client::org_kde_plasma_window::OrgKdePlasmaWindow;

use crate::wl::{
    STATE_ACTIVE, STATE_FULLSCREEN, STATE_KEEP_ABOVE, STATE_KEEP_BELOW, STATE_MAXIMIZED,
    STATE_MINIMIZED, STATE_ON_ALL_DESKTOPS,
};

#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Command {
    /// The surface finished loading; resend the current task + pin lists.
    Ready,
    /// The startup layout settled (row at resting width; the icon reveal
    /// choreography itself waits for visibility).
    StartupDone,
    /// The frontend is about to start its one-time icon-entry choreography.
    /// Visibility changes are held until the matching completion message.
    StartupRevealStarted,
    /// The one-time icon-entry choreography finished (or there were no icons).
    StartupRevealDone,
    /// The surface crossed a frame boundary while holding a generation-matched
    /// reveal off screen. The host may now start both visual layers.
    RevealReady {
        generation: u64,
    },
    /// The frontend's transform transition for this reveal finished. Physical
    /// pointer handoff may now complete; edge-triggered zoom may already be active.
    RevealFinished {
        generation: u64,
    },
    /// Per-frame eased visibility-slide progress (0 = hidden rest, 1 = shown)
    /// from the frontend's slide clock; relayed to the plate so both surfaces
    /// present one curve.
    SlideProgress {
        generation: u64,
        p: f64,
        /// Icon-layer travel in logical px. The plate displaces by the same
        /// pixels (rigid assembly) rather than the same fraction of its own,
        /// shorter travel — fraction-sync is relative motion mid-slide.
        #[serde(default)]
        travel: f64,
    },
    /// The frontend's hide slide landed at the hidden rest position.
    HideFinished {
        generation: u64,
    },
    /// The dock's startup or reveal was stuck and the dock rescued it: its
    /// watchdog, its stuck check, or the host's `startupRescue` (`reason`);
    /// `gate` is the startup gate's state before the rescue.
    StartupRescued {
        #[serde(default)]
        reason: String,
        #[serde(default)]
        gate: String,
    },
    /// Launch an app by desktop id (used for pinned, not-running apps).
    Launch {
        app_id: String,
    },
    /// Launch a named .desktop Action from an app's desktop entry.
    LaunchAction {
        app_id: String,
        action: String,
    },
    Pin {
        app_id: String,
    },
    /// New pin order (stable pin ids, left to right) from a drag-reorder.
    Reorder {
        order: Vec<String>,
    },
    /// Hold/release dock visibility for the frontend's internal pointer reorder.
    /// This is distinct from an external Wayland data-device drag, whose surface
    /// enter/leave events are tracked by the host directly.
    ReorderDrag {
        on: bool,
    },
    /// The dock surface's icon window lost its Wayland surface (KWin destroys
    /// layer surfaces whose output goes away; Quickshell only closes the
    /// window). It shows again on `restackIcons` (src/icon_stacking.rs).
    SurfaceLost,
    /// The dock surface's pointer: `inside` false is a leave; otherwise enter
    /// (first) or motion, in surface coordinates.
    SurfacePointer {
        inside: bool,
        #[serde(default)]
        x: f64,
        #[serde(default)]
        y: f64,
    },
    /// A drag-and-drop session is over the dock surface (`inside`) or has left
    /// or dropped.
    SurfaceDrag { inside: bool },
    /// Add a separator pin (ZPR-26) at `at` (among the pinned entries; None = end).
    AddSeparator {
        #[serde(default)]
        at: Option<usize>,
    },
    /// Remove any pin by its stable id (separators, and later non-app pins).
    RemovePin {
        id: String,
    },
    /// Replace a pin's complete presentation override atomically. Missing fields
    /// revert to source-derived presentation.
    SetPresentation {
        id: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        icon: Option<IconOverrideInput>,
        #[serde(default)]
        validate_icon: bool,
    },
    /// Invalidate and resolve an icon override again (the first supported reload
    /// policy; automatic file/theme monitoring can build on the same cache).
    ReloadPresentationIcon {
        id: String,
    },
    /// Replace or clear a pin's complete window-match specification.
    SetMatch {
        id: String,
        #[serde(default)]
        match_spec: Option<crate::pins::MatchSpec>,
    },
    /// Open the native edit dialog for a pinned tile. Host composes the dialog
    /// spec from authoritative pin state and owns the validate→persist loop.
    EditPin {
        id: String,
        offset_x: f64,
        bottom: f64,
        focus: String,
    },
    /// Open the native (Qt/Kvantum) right-click context menu. `spec` (offsetX /
    /// bottom / items) goes to the surfboard-menu helper, with tooltip geometry
    /// added for root icon/dock menus when menu arrows are enabled. The chosen action
    /// id comes back via window.__dock.menuResult.
    Menu {
        spec: serde_json::Value,
    },
    /// Move the optional root menu arrow without rebuilding its action snapshot.
    MenuAnchor {
        token: String,
        offset_x: f64,
    },
    /// Dismiss any currently-open native context menu without running an action.
    CloseMenu,
    /// Open (or retarget) the thumbnail hover popup (docs/thumbnail-popup.md).
    /// `spec` (token / offsetX / bottom / icon / windows) goes verbatim to the
    /// surfboard-thumbnailer helper; its NDJSON events come back via
    /// window.__dock.thumbEvent.
    Thumbs {
        spec: serde_json::Value,
    },
    /// Replacement spec for the open popup (window set/state changed).
    UpdateThumbs {
        spec: serde_json::Value,
    },
    /// Move only the open popup's pointer. The popup body keeps its stable rest
    /// anchor while this follows the icon's live magnified visual centre.
    ThumbAnchor {
        offset_x: f64,
    },
    /// Dismiss the thumbnail popup (frontend-owned grace timer expired, or a
    /// hard dismissal: click, scroll, menu, drag, drop, edit).
    CloseThumbs,
    /// Toggle the authoritative folder pin at the dock's logical anchor.
    Stack { id: String, offset_x: f64, bottom: f64 },
    /// Move only the open stack's pointer to its folder tile's live centre.
    StackAnchor { id: String, offset_x: f64 },
    CloseStack,
    /// Keep the stacks helper running (`warm`) or stop it: sent while any
    /// folder is pinned, and when the last one goes.
    StackHelper { warm: bool },
    StackSettings { id: String, change: crate::stack_settings::Change },
    OpenFolder { id: String },
    /// Re-read externally editable dock content, refresh presentation caches,
    /// then restart only the dock surface. Native helpers stay resident.
    ReloadDock,
    /// Ask the user service manager to replace the complete Surfboard service,
    /// including every native helper process in its control group.
    RestartSurfboard,
    /// Ask the user service manager to stop the Surfboard service until the
    /// next graphical session starts it again (the dock menu's Quit Dock).
    QuitSurfboard,
    /// Open or raise the Settings window (its own process).
    OpenSettings,
    /// Dock float mode (ZPR-9). Forwarded to the plate so it repositions
    /// (docked = flush + flat lower corners); the frontend geometry keys off
    /// it too.
    DockMode {
        mode: crate::config::DockMode,
    },
    /// Local paths or file URIs dropped onto the dock from another app. The host
    /// validates them through the same pipeline as its D-Bus control endpoint.
    PinDrop {
        uris: Vec<String>,
        /// insert position among the pinned apps (from the drop x); None = append.
        #[serde(default)]
        at: Option<usize>,
    },
    Activate {
        uuid: String,
    },
    Minimize {
        uuid: String,
    },
    Close {
        uuid: String,
    },
    /// Toggle one window-state bit (context-menu "More" section). `state` is
    /// one of: "minimized" | "maximized" | "fullscreen" | "above" | "below".
    WindowState {
        uuid: String,
        state: String,
        on: bool,
    },
    /// Start an interactive (compositor-driven) move of the window.
    WindowMove {
        uuid: String,
    },
    /// Start an interactive (compositor-driven) resize of the window.
    WindowResize {
        uuid: String,
    },
    /// Move the window to exactly one virtual desktop: clear on-all-desktops,
    /// enter `desktop`, then leave every id in `leave` (the window's previous
    /// desktops, known to the frontend from the task stream).
    WindowDesktop {
        uuid: String,
        desktop: String,
        #[serde(default)]
        leave: Vec<String>,
    },
    /// Put the window on all virtual desktops (or back on the current one).
    WindowAllDesktops {
        uuid: String,
        on: bool,
        #[serde(default)]
        desktop: Option<String>,
        #[serde(default)]
        leave: Vec<String>,
    },
    /// Create a new virtual desktop and add the window to it (KWin consents);
    /// with `leave` (the window's other desktops) it moves there instead.
    WindowNewDesktop {
        uuid: String,
        #[serde(default)]
        leave: Vec<String>,
    },
    /// Add the window to `desktop` or take it off (the titlebar menu's
    /// per-desktop checkbox). Off its last desktop, KWin puts it on all.
    WindowToggleDesktop {
        uuid: String,
        desktop: String,
        on: bool,
    },
    /// Put the window on `activity` or take it off (Show in Activities). Off
    /// its last activity, the window is on all of them.
    WindowActivity {
        uuid: String,
        activity: String,
        on: bool,
    },
    /// Put the window on `activity` alone: enter it, then leave every one in
    /// `leave` (the window's others). Entered first, so it is never on none,
    /// which would put it on all.
    WindowMoveActivity {
        uuid: String,
        activity: String,
        #[serde(default)]
        leave: Vec<String>,
    },
    /// Put the window on all activities (leave every one in `leave`, the
    /// window's activities), or only on `activity` (the current one).
    WindowAllActivities {
        uuid: String,
        on: bool,
        #[serde(default)]
        activity: Option<String>,
        #[serde(default)]
        leave: Vec<String>,
    },
    /// Media verb for an MPRIS player (context-menu slice 3): `player` is the
    /// well-known org.mpris.MediaPlayer2.* bus name from the setPlayers push,
    /// `verb` one of "previous" | "playpause" | "next" | "stop".
    Mpris {
        player: String,
        verb: String,
    },
    /// Fetch Recent Files for one app menu. The opaque request id includes a
    /// frontend-session nonce so a reply from before a reload cannot collide.
    RecentFiles {
        request_id: String,
        app_id: String,
    },
    /// Global Recent Files gate. Per-app overrides remain in config and win
    /// over this value when the full settings UI exposes them.
    SetRecentsEnabled {
        enabled: bool,
    },
    /// Persist the Recent Files cap, clamped by the host to 1..=10.
    SetRecentsLimit {
        limit: u8,
    },
    /// Thumbnail popup on single-window tiles too (dock-menu quick toggle).
    SetThumbsSingle {
        enabled: bool,
    },
    /// Replace the complete interaction/animation contract.
    SetBehaviorSettings {
        settings: crate::config::BehaviorSettings,
    },
    /// Open a provider-supplied URI through the app's own desktop entry.
    OpenUri {
        app_id: String,
        uri: String,
    },
    /// The dock surface's size (max zoom) + exclusive-zone height
    /// (resting, applied to the plate window). Sent on tile-count changes only.
    Layout {
        w: f64,
        h: f64,
        zone: f64,
        margin: f64,
    },
    /// Current frosted-plate size. Sent while hovering with frontend-side
    /// quantization/hysteresis so the real blurred window breathes without
    /// chasing every tiny cursor movement.
    Plate {
        w: f64,
        h: f64,
        /// This width is already a frame of the frontend's magnification ramp,
        /// so the plate must apply it as-is. Its own width ease is for STEP
        /// changes (a pin landing, startup); running it over an eased stream
        /// filters the ramp a second time and the plate drifts off the icons.
        #[serde(default)]
        snap: bool,
    },
    /// Interactive silhouette of the dock (pill width x zoom-envelope height),
    /// centred on the bottom of the icon window. Applied as the layer-shell
    /// input region so clicks in the transparent margins fall through.
    Input {
        w: f64,
        h: f64,
    },
    /// Resting on-screen rectangles of each app's dock icon (in anchor-surface
    /// coordinates), so the host can call org_kde_plasma_window.set_minimized_geometry
    /// per window — minimize/restore then animate toward our dock icon rather than
    /// the taskmanager entry. Sent on tile-set / layout changes.
    MinGeom {
        rects: Vec<MinRect>,
    },
    /// Current tooltip blur rect, measured by the frontend and drawn by the
    /// native plate process so compositor blur applies behind the label.
    Tooltip {
        visible: bool,
        cx: f64,
        w: f64,
        h: f64,
        bottom: f64,
        #[serde(default)]
        name: String,
    },
}

#[derive(serde::Deserialize)]
pub struct IconOverrideInput {
    pub src: String,
    pub value: String,
}

/// One app's dock-icon rectangle (anchor-surface coords) for minimize-geometry.
#[derive(serde::Deserialize)]
pub struct MinRect {
    pub uuid: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub fn parse(raw: &str) -> Option<Command> {
    match serde_json::from_str(raw) {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("[bridge] ignoring bad message {raw:?}: {e}");
            None
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SettingsCommand {
    Ready,
    SurfacePreview {
        patch: crate::config::SurfaceSettingsPatch,
    },
    SurfaceCommit {
        patch: crate::config::SurfaceSettingsPatch,
    },
    ResetSurface {
        target: SurfaceTarget,
    },
    LayoutPreview {
        patch: crate::config::LayoutSettingsPatch,
    },
    LayoutCommit {
        patch: crate::config::LayoutSettingsPatch,
    },
    ResetLayout,
    DockMode {
        mode: crate::config::DockMode,
    },
    BehaviorPreview {
        patch: crate::config::BehaviorSettingsPatch,
    },
    BehaviorCommit {
        patch: crate::config::BehaviorSettingsPatch,
    },
    ResetBehavior,
    PreviewSettingsPreview {
        patch: crate::config::WindowPreviewSettingsPatch,
    },
    PreviewSettingsCommit {
        patch: crate::config::WindowPreviewSettingsPatch,
    },
    SetPreviewSingle {
        enabled: bool,
    },
    /// Without a target, the whole Window previews page (eligibility, size
    /// and appearance); with one, that group alone.
    ResetPreviewSettings {
        #[serde(default)]
        target: Option<crate::config::PreviewTarget>,
    },
    FilesMenuPreview {
        patch: crate::config::FilesMenuSettingsPatch,
    },
    FilesMenuCommit {
        patch: crate::config::FilesMenuSettingsPatch,
    },
    RecentOverride {
        app_id: String,
        enabled: Option<bool>,
    },
    ResetFilesMenu,
    StacksPreview {
        patch: crate::config::stacks::StackSettingsPatch,
    },
    StacksCommit {
        patch: crate::config::stacks::StackSettingsPatch,
    },
    ResetStacks {
        target: crate::config::stacks::StackTarget,
    },
    SavePreset {
        name: String,
    },
    LoadPreset {
        name: String,
    },
    DeletePreset {
        name: String,
    },
    /// Write one saved preset - or the live settings, when `name` is absent -
    /// to a JSON file the user picks through the desktop's file chooser.
    ExportPreset {
        #[serde(default)]
        name: Option<String>,
        /// Explicitly transient and off by default: a recipient's dock layout
        /// must never hitch a ride with shared appearance settings silently.
        #[serde(default)]
        include_pins: bool,
    },
    /// Pick a preset file, validate its envelope, then prompt (in the shared
    /// surfboard-dialog) for the name it should join the list under.
    ImportPreset,
    /// Re-read the presets directory. The window does this when it opens; this
    /// is the same thing on demand, for a file added or removed while it is up.
    RescanPresets,
    LoadDefaults,
    ResyncBetterBlur,
    ReloadDock,
    RestartSurfboard,
    /// Re-probe the running build vs the source tree (Updates section).
    CheckUpdates,
    /// Open an external link in the default browser. The handler only
    /// accepts http(s) URLs.
    OpenUrl {
        url: String,
    },
}

#[derive(Clone, Copy, serde::Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SurfaceTarget {
    Plate,
    Tooltip,
    IconShadow,
    CounterBadge,
    All,
}

pub fn parse_settings(raw: &str) -> Option<SettingsCommand> {
    match serde_json::from_str(raw) {
        Ok(command) => Some(command),
        Err(error) => {
            eprintln!("[settings] ignoring bad message {raw:?}: {error}");
            None
        }
    }
}

/// org_kde_plasma_window's first version with activity requests and events.
const ACTIVITIES_SINCE: u32 = 14;

/// Apply a window-control command against the live proxies, then flush.
pub fn control(cmd: &Command, proxies: &HashMap<String, OrgKdePlasmaWindow>, conn: &Connection) {
    match cmd {
        // clear minimized + set active in one atomic set_state
        Command::Activate { uuid } => {
            if let Some(w) = proxies.get(uuid) {
                w.set_state(STATE_ACTIVE | STATE_MINIMIZED, STATE_ACTIVE);
            }
        }
        Command::Minimize { uuid } => {
            if let Some(w) = proxies.get(uuid) {
                w.set_state(STATE_MINIMIZED, STATE_MINIMIZED);
            }
        }
        Command::Close { uuid } => {
            if let Some(w) = proxies.get(uuid) {
                w.close();
            }
        }
        Command::WindowState { uuid, state, on } => {
            let Some(w) = proxies.get(uuid) else { return };
            let bit = match state.as_str() {
                "minimized" => STATE_MINIMIZED,
                "maximized" => STATE_MAXIMIZED,
                "fullscreen" => STATE_FULLSCREEN,
                "above" => STATE_KEEP_ABOVE,
                "below" => STATE_KEEP_BELOW,
                other => {
                    eprintln!("[bridge] unknown window state {other:?}");
                    return;
                }
            };
            w.set_state(bit, if *on { bit } else { 0 });
        }
        Command::WindowMove { uuid } => {
            if let Some(w) = proxies.get(uuid) {
                w.request_move();
            }
        }
        Command::WindowResize { uuid } => {
            if let Some(w) = proxies.get(uuid) {
                w.request_resize();
            }
        }
        Command::WindowDesktop {
            uuid,
            desktop,
            leave,
        } => {
            if let Some(w) = proxies.get(uuid) {
                w.set_state(STATE_ON_ALL_DESKTOPS, 0);
                w.request_enter_virtual_desktop(desktop.clone());
                for id in leave {
                    if id != desktop {
                        w.request_leave_virtual_desktop(id.clone());
                    }
                }
            }
        }
        Command::WindowAllDesktops {
            uuid,
            on,
            desktop,
            leave,
        } => {
            if let Some(w) = proxies.get(uuid) {
                if *on {
                    for id in leave {
                        w.request_leave_virtual_desktop(id.clone());
                    }
                } else {
                    w.set_state(STATE_ON_ALL_DESKTOPS, 0);
                    if let Some(id) = desktop {
                        w.request_enter_virtual_desktop(id.clone());
                    }
                }
            }
        }
        Command::WindowNewDesktop { uuid, leave } => {
            if let Some(w) = proxies.get(uuid) {
                w.set_state(STATE_ON_ALL_DESKTOPS, 0);
                w.request_enter_new_virtual_desktop();
                // Entered first, so the window never runs out of desktops.
                for id in leave {
                    w.request_leave_virtual_desktop(id.clone());
                }
            }
        }
        Command::WindowToggleDesktop { uuid, desktop, on } => {
            if let Some(w) = proxies.get(uuid) {
                if *on {
                    w.set_state(STATE_ON_ALL_DESKTOPS, 0);
                    w.request_enter_virtual_desktop(desktop.clone());
                } else {
                    w.request_leave_virtual_desktop(desktop.clone());
                }
            }
        }
        // Activity requests came with version 14 of the window interface.
        Command::WindowActivity { uuid, activity, on } => {
            if let Some(w) = proxies.get(uuid).filter(|w| w.version() >= ACTIVITIES_SINCE) {
                if *on {
                    w.request_enter_activity(activity.clone());
                } else {
                    w.request_leave_activity(activity.clone());
                }
            }
        }
        Command::WindowMoveActivity { uuid, activity, leave } => {
            if let Some(w) = proxies.get(uuid).filter(|w| w.version() >= ACTIVITIES_SINCE) {
                w.request_enter_activity(activity.clone());
                for id in leave.iter().filter(|id| *id != activity) {
                    w.request_leave_activity(id.clone());
                }
            }
        }
        Command::WindowAllActivities {
            uuid,
            on,
            activity,
            leave,
        } => {
            if let Some(w) = proxies.get(uuid).filter(|w| w.version() >= ACTIVITIES_SINCE) {
                if *on {
                    for id in leave {
                        w.request_leave_activity(id.clone());
                    }
                } else if let Some(id) = activity {
                    w.request_enter_activity(id.clone());
                }
            }
        }
        _ => {}
    }
    let _ = conn.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plate_snap_defaults_off_so_step_resizes_keep_easing() {
        assert!(matches!(
            parse(r#"{"type":"plate","w":900,"h":82}"#),
            Some(Command::Plate { snap: false, .. })
        ));
        assert!(matches!(
            parse(r#"{"type":"plate","w":900,"h":82,"snap":true}"#),
            Some(Command::Plate {
                w,
                h,
                snap: true
            }) if w == 900.0 && h == 82.0
        ));
    }

    #[test]
    fn startup_choreography_has_distinct_start_and_finish_messages() {
        assert!(matches!(
            parse(r#"{"type":"startuprevealstarted"}"#),
            Some(Command::StartupRevealStarted)
        ));
        assert!(matches!(
            parse(r#"{"type":"startuprevealdone"}"#),
            Some(Command::StartupRevealDone)
        ));
        assert!(matches!(
            parse(r#"{"type":"startuprescued","reason":"stuck","gate":"step=init"}"#),
            Some(Command::StartupRescued { reason, gate }) if reason == "stuck" && gate == "step=init"
        ));
        assert!(matches!(
            parse(r#"{"type":"startuprescued"}"#),
            Some(Command::StartupRescued { reason, gate }) if reason.is_empty() && gate.is_empty()
        ));
        assert!(matches!(parse(r#"{"type":"surfacelost"}"#), Some(Command::SurfaceLost)));
        assert!(matches!(
            parse(r#"{"type":"revealready","generation":42}"#),
            Some(Command::RevealReady { generation: 42 })
        ));
        assert!(matches!(
            parse(r#"{"type":"revealfinished","generation":42}"#),
            Some(Command::RevealFinished { generation: 42 })
        ));
        assert!(matches!(
            parse(r#"{"type":"slideprogress","generation":7,"p":0.5}"#),
            Some(Command::SlideProgress { generation: 7, .. })
        ));
        assert!(matches!(
            parse(r#"{"type":"hidefinished","generation":7}"#),
            Some(Command::HideFinished { generation: 7 })
        ));
    }

    #[test]
    fn reorder_drag_visibility_lease_is_typed() {
        assert!(matches!(
            parse(r#"{"type":"reorderdrag","on":true}"#),
            Some(Command::ReorderDrag { on: true })
        ));
        assert!(matches!(
            parse(r#"{"type":"reorderdrag","on":false}"#),
            Some(Command::ReorderDrag { on: false })
        ));
    }

    #[test]
    fn thumbnail_arrow_anchor_is_a_typed_lightweight_update() {
        assert!(matches!(
            parse(r#"{"type":"thumbanchor","offset_x":-412.5}"#),
            Some(Command::ThumbAnchor { offset_x }) if offset_x == -412.5
        ));
    }

    #[test]
    fn stack_arrow_anchor_names_its_folder() {
        assert!(matches!(
            parse(r#"{"type":"stackanchor","id":"pin-1","offset_x":212.25}"#),
            Some(Command::StackAnchor { id, offset_x }) if id == "pin-1" && offset_x == 212.25
        ));
        assert!(matches!(
            parse(r#"{"type":"stackhelper","warm":true}"#),
            Some(Command::StackHelper { warm: true })
        ));
        assert!(matches!(
            parse(r#"{"type":"stackhelper","warm":false}"#),
            Some(Command::StackHelper { warm: false })
        ));
    }

    #[test]
    fn settings_commands_use_separate_typed_protocols() {
        assert!(matches!(
            parse(r#"{"type":"opensettings"}"#),
            Some(Command::OpenSettings)
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"ready"}"#),
            Some(SettingsCommand::Ready)
        ));
        assert!(matches!(
            parse_settings(
                r##"{"type":"surfacepreview","patch":{"plate":{"radius":31.5,"outline_style":"glass","outer_outline_color":"#234567","glass_rim_light":0.4,"glass_outer_plus_darker":false,"glass_outer_corner_reach":0.2},"tooltip":{"glass_outer_plus_darker":false,"glass_outer_center_strength":0.8},"counter_badge":{"size":24,"background_color":"#123456"}}}"##
            ),
            Some(SettingsCommand::SurfacePreview { patch })
                if patch.plate.as_ref().is_some_and(|plate|
                    plate.radius == Some(31.5)
                        && plate.outline_style.as_deref() == Some("glass")
                        && plate.outer_outline_color.as_deref() == Some("#234567")
                        && plate.glass_rim_light == Some(0.4)
                        && plate.glass_outer_plus_darker == Some(false)
                        && plate.glass_outer_corner_reach == Some(0.2)
                )
                && patch.tooltip.as_ref().is_some_and(|tooltip|
                    tooltip.glass_outer_plus_darker == Some(false)
                        && tooltip.glass_outer_center_strength == Some(0.8)
                )
                && patch.counter_badge.as_ref().is_some_and(|badge|
                    badge.size == Some(24.0)
                        && badge.background_color.as_deref() == Some("#123456")
                )
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"resetsurface","target":"tooltip"}"#),
            Some(SettingsCommand::ResetSurface {
                target: SurfaceTarget::Tooltip
            })
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"resetsurface","target":"counterbadge"}"#),
            Some(SettingsCommand::ResetSurface {
                target: SurfaceTarget::CounterBadge
            })
        ));
        assert!(matches!(
            parse_settings(
                r#"{"type":"surfacecommit","patch":{"counter_badge":{"enabled":false,"label":"asterisk","asterisk_size":16}}}"#
            ),
            Some(SettingsCommand::SurfaceCommit { patch })
                if patch.counter_badge.as_ref().is_some_and(|badge|
                    badge.enabled == Some(false)
                        && badge.label == Some(crate::config::CounterBadgeLabel::Asterisk)
                        && badge.asterisk_size == Some(16.0)
                )
        ));
        assert!(
            parse_settings(r#"{"type":"surfacepreview","patch":{"plate":{"unknown":1}}}"#)
                .is_none()
        );
        assert!(matches!(
            parse_settings(
                r#"{"type":"stackspreview","patch":{"grid":{"match_plate":false,"glass":{"radius":30}},"video":{"max_source_mb":null},"fan":{"bend":90}}}"#
            ),
            Some(SettingsCommand::StacksPreview { patch })
                if patch.grid.as_ref().is_some_and(|grid|
                    grid.match_plate == Some(false)
                        && grid.glass.as_ref().is_some_and(|glass| glass.radius == Some(30.0))
                )
                && patch.video.as_ref().is_some_and(|video| video.max_source_mb == Some(None))
                && patch.fan.as_ref().is_some_and(|fan| fan.bend == Some(90.0))
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"stackscommit","patch":{"thumbnails":{"shadow":false}}}"#),
            Some(SettingsCommand::StacksCommit { patch })
                if patch.thumbnails.as_ref().is_some_and(|t| t.shadow == Some(false))
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"resetstacks","target":"new_pins"}"#),
            Some(SettingsCommand::ResetStacks {
                target: crate::config::stacks::StackTarget::NewPins
            })
        ));
        assert!(parse_settings(r#"{"type":"stackscommit","patch":{"grid":{"blur":1}}}"#).is_none());
        assert!(matches!(
            parse_settings(r#"{"type":"resetpreviewsettings"}"#),
            Some(SettingsCommand::ResetPreviewSettings { target: None })
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"resetpreviewsettings","target":"appearance"}"#),
            Some(SettingsCommand::ResetPreviewSettings {
                target: Some(crate::config::PreviewTarget::Appearance)
            })
        ));
        assert!(parse_settings(r#"{"type":"resetpreviewsettings","target":"size"}"#).is_none());
        assert!(matches!(
            parse_settings(r#"{"type":"stackscommit","patch":{"new_pins":{"sort":"added"}}}"#),
            Some(SettingsCommand::StacksCommit { patch })
                if patch.new_pins.as_ref().is_some_and(|pins| pins.sort == Some(crate::stack_settings::Sort::Added))
        ));
        assert!(matches!(
            parse(
                r#"{"type":"stacksettings","id":"pin","change":{"setting":"sort","value":"kind"}}"#
            ),
            Some(Command::StackSettings {
                change: crate::stack_settings::Change::Sort(crate::stack_settings::Sort::Kind),
                ..
            })
        ));
        assert!(matches!(
            parse_settings(
                r#"{"type":"layoutpreview","patch":{"icon_size":62,"max_zoom":2.1,"indicator_size":7}}"#
            ),
            Some(SettingsCommand::LayoutPreview { patch })
                if patch.icon_size == Some(62.0)
                    && patch.max_zoom == Some(2.1)
                    && patch.indicator_size == Some(7.0)
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"resetlayout"}"#),
            Some(SettingsCommand::ResetLayout)
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"savepreset","name":"Work"}"#),
            Some(SettingsCommand::SavePreset { name }) if name == "Work"
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"exportpreset","name":"Work","include_pins":true}"#),
            Some(SettingsCommand::ExportPreset { name: Some(name), include_pins: true }) if name == "Work"
        ));
        // no name = export whatever the dock is running right now
        assert!(matches!(
            parse_settings(r#"{"type":"exportpreset"}"#),
            Some(SettingsCommand::ExportPreset { name: None, include_pins: false })
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"importpreset"}"#),
            Some(SettingsCommand::ImportPreset)
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"rescanpresets"}"#),
            Some(SettingsCommand::RescanPresets)
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"loaddefaults"}"#),
            Some(SettingsCommand::LoadDefaults)
        ));
        assert!(parse_settings(r#"{"type":"layoutcommit","patch":{"not_a_metric":1}}"#).is_none());
        assert!(matches!(
            parse_settings(
                r#"{"type":"behaviorpreview","patch":{"hover_delay_ms":120}}"#
            ),
            Some(SettingsCommand::BehaviorPreview { patch })
                if patch.hover_delay_ms == Some(120)
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"dockmode","mode":"docked"}"#),
            Some(SettingsCommand::DockMode { mode }) if mode == crate::config::DockMode::Docked
        ));
        assert!(
            parse_settings(r#"{"type":"behaviorcommit","patch":{"unknown_timing":1}}"#).is_none()
        );
        assert!(matches!(
            parse_settings(
                r#"{"type":"previewsettingspreview","patch":{"thumbnail_width":320,"tile_gap":18}}"#
            ),
            Some(SettingsCommand::PreviewSettingsPreview { patch })
                if patch.thumbnail_width == Some(320.0) && patch.tile_gap == Some(18.0)
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"setpreviewsingle","enabled":true}"#),
            Some(SettingsCommand::SetPreviewSingle { enabled: true })
        ));
        assert!(parse_settings(
            r#"{"type":"previewsettingscommit","patch":{"unknown_geometry":1}}"#
        )
        .is_none());
        assert!(matches!(
            parse_settings(
                r#"{"type":"filesmenupreview","patch":{"recent_limit":6,"media_controls":false}}"#
            ),
            Some(SettingsCommand::FilesMenuPreview { patch })
                if patch.recent_limit == Some(6) && patch.media_controls == Some(false)
        ));
        assert!(matches!(
            parse_settings(
                r#"{"type":"recentoverride","app_id":"org.example.Editor","enabled":null}"#
            ),
            Some(SettingsCommand::RecentOverride { app_id, enabled: None })
                if app_id == "org.example.Editor"
        ));
        assert!(
            parse_settings(r#"{"type":"filesmenucommit","patch":{"unknown_provider":true}}"#)
                .is_none()
        );
        assert!(matches!(
            parse_settings(r#"{"type":"resyncbetterblur"}"#),
            Some(SettingsCommand::ResyncBetterBlur)
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"reloaddock"}"#),
            Some(SettingsCommand::ReloadDock)
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"restartsurfboard"}"#),
            Some(SettingsCommand::RestartSurfboard)
        ));
        assert!(matches!(
            parse(r#"{"type":"reloaddock"}"#),
            Some(Command::ReloadDock)
        ));
        assert!(matches!(
            parse(r#"{"type":"restartsurfboard"}"#),
            Some(Command::RestartSurfboard)
        ));
        assert!(matches!(
            parse(r#"{"type":"quitsurfboard"}"#),
            Some(Command::QuitSurfboard)
        ));
        assert!(matches!(
            parse(r#"{"type":"windownewdesktop","uuid":"w"}"#),
            Some(Command::WindowNewDesktop { uuid, leave }) if uuid == "w" && leave.is_empty()
        ));
        assert!(matches!(
            parse(r#"{"type":"windownewdesktop","uuid":"w","leave":["d1"]}"#),
            Some(Command::WindowNewDesktop { leave, .. }) if leave == ["d1"]
        ));
        assert!(matches!(
            parse(r#"{"type":"windowtoggledesktop","uuid":"w","desktop":"d2","on":false}"#),
            Some(Command::WindowToggleDesktop { desktop, on: false, .. }) if desktop == "d2"
        ));
        assert!(matches!(
            parse(r#"{"type":"windowactivity","uuid":"w","activity":"a","on":true}"#),
            Some(Command::WindowActivity { activity, on: true, .. }) if activity == "a"
        ));
        assert!(matches!(
            parse(r#"{"type":"windowmoveactivity","uuid":"w","activity":"b","leave":["a"]}"#),
            Some(Command::WindowMoveActivity { activity, leave, .. }) if activity == "b" && leave == ["a"]
        ));
        assert!(matches!(
            parse(r#"{"type":"windowallactivities","uuid":"w","on":true,"leave":["a","b"]}"#),
            Some(Command::WindowAllActivities { on: true, activity: None, leave, .. }) if leave == ["a", "b"]
        ));
        assert!(matches!(
            parse_settings(r#"{"type":"openurl","url":"https://example.com"}"#),
            Some(SettingsCommand::OpenUrl { url }) if url == "https://example.com"
        ));
    }
}
