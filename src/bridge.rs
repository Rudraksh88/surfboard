//! Svelte -> Rust command protocol (arrives via the "dock" script message handler).

use std::collections::HashMap;

use wayland_client::Connection;
use wayland_protocols_plasma::plasma_window_management::client::org_kde_plasma_window::OrgKdePlasmaWindow;

const STATE_ACTIVE: u32 = 0x1;
const STATE_MINIMIZED: u32 = 0x2;

#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Command {
    /// Frontend finished loading; resend the current task + pin lists.
    Ready,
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
    /// Enable/release on-demand keyboard focus for an in-dock text edit. The
    /// layer-shell surface is keyboard-inert outside this short-lived mode.
    EditFocus {
        on: bool,
    },
    /// The frontend input has received focus; release exclusivity while retaining
    /// on-demand keyboard interaction so click-away can move focus elsewhere.
    EditFocusSettled,
    /// Open the native (Qt/Kvantum) right-click context menu. `spec` (offsetX /
    /// bottom / items) is forwarded verbatim to the svelte-dock-menu helper; the
    /// chosen action id comes back via window.__dock.menuResult.
    Menu {
        spec: serde_json::Value,
    },
    /// Dismiss any currently-open native context menu without running an action.
    CloseMenu,
    /// Open the WebKit web inspector on the icon webview (Dev menu, ZPR-11).
    Inspector,
    /// Dock float mode (ZPR-9): "floating" | "docked". Forwarded to the plate so it
    /// repositions (docked = flush + bottom off-screen); the frontend geometry keys
    /// off it too.
    DockMode {
        mode: String,
    },
    /// URIs dropped onto the dock from another app; pin any that resolve to a
    /// valid installed .desktop application.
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
    /// Icon window size to reserve (max zoom) + exclusive-zone height
    /// (resting, applied to the plate window). Sent on tile-count changes only.
    Layout {
        w: f64,
        h: f64,
        zone: f64,
    },
    /// Current frosted-plate size. Sent while hovering with frontend-side
    /// quantization/hysteresis so the real blurred window breathes without
    /// chasing every tiny cursor movement.
    Plate {
        w: f64,
        h: f64,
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
        _ => {}
    }
    let _ = conn.flush();
}
