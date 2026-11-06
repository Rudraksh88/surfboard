//! Persisted dock settings. This remains deliberately small until the full
//! settings UI lands, but normalization belongs here so every caller sees a
//! valid runtime value even when config.json was edited by hand.

use std::collections::HashMap;

pub const RECENT_FILES_LIMIT_MAX: u8 = 10;

/// Floating versus flush presentation (ZPR-9). Persisted as its lowercase key;
/// unknown or missing keys fall back to the default instead of failing the
/// whole load, which is the contract the old `String` + normalization had.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DockMode {
    #[default]
    Floating,
    Docked,
}

impl DockMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Floating => "floating",
            Self::Docked => "docked",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "floating" => Some(Self::Floating),
            "docked" => Some(Self::Docked),
            _ => None,
        }
    }

    pub const fn is_docked(self) -> bool {
        matches!(self, Self::Docked)
    }
}

/// Window-management visibility policy. Independent from [`DockMode`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VisibilityMode {
    #[default]
    AlwaysVisible,
    OnTop,
    AutoHide,
    DodgeWindows,
}

impl VisibilityMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AlwaysVisible => "always_visible",
            Self::OnTop => "on_top",
            Self::AutoHide => "auto_hide",
            Self::DodgeWindows => "dodge_windows",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "always_visible" => Some(Self::AlwaysVisible),
            "on_top" => Some(Self::OnTop),
            "auto_hide" => Some(Self::AutoHide),
            "dodge_windows" => Some(Self::DodgeWindows),
            _ => None,
        }
    }

    /// Only the always-visible policy asks the compositor for a strut.
    pub const fn reserves_space(self) -> bool {
        matches!(self, Self::AlwaysVisible)
    }

    pub const fn can_hide(self) -> bool {
        matches!(self, Self::AutoHide | Self::DodgeWindows)
    }
}

/// Launch feedback variant. The keys are the frontend's animation ids, kept
/// verbatim so persisted configs and the settings wire format are unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LaunchAnimation {
    /// "Bounce".
    #[default]
    Bounce,
    /// "Elastic".
    Elastic,
    /// Recent macOS-style slow, single bounce.
    MacOs,
}

impl LaunchAnimation {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bounce => "a",
            Self::Elastic => "c",
            Self::MacOs => "m",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "a" => Some(Self::Bounce),
            "c" => Some(Self::Elastic),
            "m" => Some(Self::MacOs),
            _ => None,
        }
    }
}

/// Label inside a multi-window badge; hiding the badge is independent so the
/// chosen label survives toggling visibility off and back on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CounterBadgeLabel {
    #[default]
    Count,
    Asterisk,
    None,
}

impl CounterBadgeLabel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Count => "count",
            Self::Asterisk => "asterisk",
            Self::None => "none",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "count" => Some(Self::Count),
            "asterisk" => Some(Self::Asterisk),
            "none" => Some(Self::None),
            _ => None,
        }
    }
}

/// Persist these enums as their stable string keys, and read them leniently:
/// a hand-edited or stale value must degrade to the default rather than kill
/// the config load. Load-time normalization used to do this by hand.
macro_rules! key_string_enum_serde {
    ($ty:ty) => {
        impl std::fmt::Display for $ty {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl serde::Serialize for $ty {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> serde::Deserialize<'de> for $ty {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let key = <String as serde::Deserialize>::deserialize(deserializer)?;
                Ok(Self::from_key(&key).unwrap_or_default())
            }
        }
    };
}

key_string_enum_serde!(DockMode);
key_string_enum_serde!(VisibilityMode);
key_string_enum_serde!(LaunchAnimation);
key_string_enum_serde!(CounterBadgeLabel);

pub mod stacks;

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Config {
    #[serde(default)]
    pub dock_mode: DockMode,
    #[serde(default)]
    pub recent_files: RecentFilesConfig,
    /// Thumbnail hover popup also on single-window tiles (default: groups only).
    #[serde(default)]
    pub thumb_single_window: bool,
    /// Geometry shared by the native Cairo surfaces and Better Blur's SDF pass.
    #[serde(default)]
    pub surfaces: SurfaceSettings,
    /// Semantic dock layout inputs. Window sizes, plate dimensions, input
    /// regions, struts, anchors, and popup shelves are derived at runtime.
    #[serde(default)]
    pub layout: LayoutSettings,
    /// Interaction and animation choices consumed live by the dock frontend.
    #[serde(default)]
    pub behavior: BehaviorSettings,
    /// Geometry of the live per-window thumbnail popup. Timing remains in
    /// Behavior because it describes pointer intent rather than rendering.
    #[serde(default)]
    pub window_previews: WindowPreviewSettings,
    /// Visibility of optional native context-menu provider sections.
    #[serde(default)]
    pub menus: MenuSettings,
    /// Folder stacks: Grid glass and selection, thumbnails, video, Fan curve,
    /// new-pin defaults and the preview cache.
    #[serde(default)]
    pub stacks: stacks::StackSettings,
    /// Last normal (non-maximized) Settings toplevel allocation.
    #[serde(default)]
    pub settings_window: SettingsWindowSettings,
    /// Presets that still live inline, from before each became its own file
    /// (crate::presets). Read so they can be migrated out, and written back
    /// only if that migration could not complete — a current config carries no
    /// such key at all.
    #[serde(default, rename = "presets", skip_serializing_if = "Vec::is_empty")]
    pub legacy_presets: Vec<SettingsPreset>,
    /// The preset used as the changed-value baseline: a name, not a path. The
    /// store resolves it, and a name with no file behind it falls back to
    /// factory defaults wherever the baseline is read.
    #[serde(default)]
    pub active_preset: Option<String>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct SurfaceSettings {
    #[serde(default)]
    pub plate: PlateShapeSettings,
    #[serde(default)]
    pub tooltip: TooltipShapeSettings,
    #[serde(default)]
    pub icon_shadow: IconShadowSettings,
    #[serde(default)]
    pub counter_badge: CounterBadgeSettings,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct PlateShapeSettings {
    /// Cairo surface radius. Better Blur currently needs a small independently
    /// tuned SDF compensation to match this path exactly at the outer fringe.
    #[serde(default = "default_plate_radius")]
    pub radius: f64,
    #[serde(default = "default_plate_blur_radius")]
    pub blur_radius: f64,
    /// Cubic corner handle as a fraction of radius (0.8 = current squircle).
    #[serde(default = "default_plate_k")]
    pub k: f64,
    #[serde(default = "default_plate_background_color")]
    pub background_color: String,
    #[serde(default = "default_plate_background_opacity")]
    pub background_opacity: f64,
    #[serde(default = "default_plate_outline_style")]
    pub outline_style: String,
    #[serde(default = "default_plate_outer_outline_color")]
    pub outer_outline_color: String,
    #[serde(default = "default_plate_inner_outline_color")]
    pub inner_outline_color: String,
    #[serde(default = "default_glass_deep_depth")]
    pub glass_deep_depth: f64,
    #[serde(default = "default_glass_deep_light")]
    pub glass_deep_light: f64,
    #[serde(default = "default_glass_rim_depth")]
    pub glass_rim_depth: f64,
    #[serde(default = "default_glass_rim_light")]
    pub glass_rim_light: f64,
    #[serde(default = "default_glass_outer_width")]
    pub glass_outer_width: f64,
    #[serde(default = "default_glass_outer_opacity")]
    pub glass_outer_opacity: f64,
    #[serde(default = "default_glass_outer_plus_darker")]
    pub glass_outer_plus_darker: bool,
    #[serde(default = "default_glass_outer_center_strength")]
    pub glass_outer_center_strength: f64,
    #[serde(default = "default_glass_outer_corner_reach")]
    pub glass_outer_corner_reach: f64,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct TooltipShapeSettings {
    #[serde(default = "default_tooltip_radius")]
    pub radius: f64,
    /// Glass defaults to the reference's near-pill body without changing the
    /// established tighter Dual radius in existing configurations.
    #[serde(default = "default_tooltip_glass_radius")]
    pub glass_radius: f64,
    /// Cubic corner handle used by the Glass squircle body. Dual intentionally
    /// keeps the historical circular-corner handle.
    #[serde(default = "default_tooltip_k")]
    pub k: f64,
    #[serde(default = "default_tooltip_background_color")]
    pub background_color: String,
    #[serde(default = "default_tooltip_background_opacity")]
    pub background_opacity: f64,
    #[serde(default = "default_plate_outline_style")]
    pub outline_style: String,
    #[serde(default = "default_tooltip_outer_outline_color")]
    pub outer_outline_color: String,
    #[serde(default = "default_tooltip_inner_outline_color")]
    pub inner_outline_color: String,
    #[serde(default = "default_tooltip_glass_deep_depth")]
    pub glass_deep_depth: f64,
    #[serde(default = "default_tooltip_glass_deep_light")]
    pub glass_deep_light: f64,
    #[serde(default = "default_tooltip_glass_rim_depth")]
    pub glass_rim_depth: f64,
    #[serde(default = "default_tooltip_glass_rim_light")]
    pub glass_rim_light: f64,
    #[serde(default = "default_tooltip_glass_outer_width")]
    pub glass_outer_width: f64,
    #[serde(default = "default_tooltip_glass_outer_opacity")]
    pub glass_outer_opacity: f64,
    /// Plus-darker edge with independently quieter horizontal contours.
    /// Disable to restore the legacy uniform source-replaced ring.
    #[serde(default = "default_tooltip_glass_outer_plus_darker")]
    pub glass_outer_plus_darker: bool,
    /// Opacity multiplier for the top, bottom, and pointer relative to sides.
    #[serde(default = "default_tooltip_glass_outer_center_strength")]
    pub glass_outer_center_strength: f64,
    /// Fraction of the body corner radius occupied by the side-darkness fade.
    #[serde(default = "default_tooltip_glass_outer_corner_reach")]
    pub glass_outer_corner_reach: f64,
    #[serde(default = "default_tooltip_arrow_height")]
    pub arrow_height: f64,
    #[serde(default = "default_tooltip_arrow_half")]
    pub arrow_half: f64,
    #[serde(default = "default_tooltip_shoulder")]
    pub shoulder: f64,
    #[serde(default = "default_tooltip_tip_radius")]
    pub tip_radius: f64,
    #[serde(default = "default_tooltip_inset")]
    pub inset: f64,
    #[serde(default = "default_tooltip_feather")]
    pub feather: f64,
    #[serde(default = "default_tooltip_padding_x")]
    pub padding_x: f64,
    #[serde(default = "default_tooltip_padding_y")]
    pub padding_y: f64,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct IconShadowSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_icon_shadow_color")]
    pub color: String,
    #[serde(default = "default_icon_shadow_key_offset_y")]
    pub key_offset_y: f64,
    #[serde(default = "default_icon_shadow_key_blur")]
    pub key_blur: f64,
    #[serde(default = "default_icon_shadow_key_opacity")]
    pub key_opacity: f64,
    #[serde(default = "default_icon_shadow_ambient_offset_y")]
    pub ambient_offset_y: f64,
    #[serde(default = "default_icon_shadow_ambient_blur")]
    pub ambient_blur: f64,
    #[serde(default = "default_icon_shadow_ambient_opacity")]
    pub ambient_opacity: f64,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct CounterBadgeSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub label: CounterBadgeLabel,
    #[serde(default = "default_counter_badge_size")]
    pub size: f64,
    #[serde(default = "default_counter_badge_font_size")]
    pub font_size: f64,
    #[serde(default = "default_counter_badge_asterisk_size")]
    pub asterisk_size: f64,
    #[serde(default = "default_counter_badge_background_color")]
    pub background_color: String,
    #[serde(default = "default_counter_badge_text_color")]
    pub text_color: String,
    #[serde(default = "default_counter_badge_outline_color")]
    pub outline_color: String,
}

/// The complete user-visible dock contract stored by a named preset.
#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct DockSettings {
    #[serde(default)]
    pub dock_mode: DockMode,
    #[serde(default)]
    pub recent_files: RecentFilesConfig,
    #[serde(default)]
    pub thumb_single_window: bool,
    #[serde(default)]
    pub surfaces: SurfaceSettings,
    #[serde(default)]
    pub layout: LayoutSettings,
    #[serde(default)]
    pub behavior: BehaviorSettings,
    #[serde(default)]
    pub window_previews: WindowPreviewSettings,
    #[serde(default)]
    pub menus: MenuSettings,
    #[serde(default)]
    pub stacks: stacks::StackSettings,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct SettingsPreset {
    pub name: String,
    #[serde(default)]
    pub settings: DockSettings,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct LayoutSettings {
    #[serde(default = "default_icon_size")]
    pub icon_size: f64,
    /// Shrink icons automatically when a full, fully magnified dock would outgrow the screen.
    #[serde(default = "default_true")]
    pub auto_fit_icons: bool,
    #[serde(default = "default_max_zoom")]
    pub max_zoom: f64,
    /// How far from the cursor the parabolic falloff still lifts an icon. Wider
    /// than the row's pitch by design — it is a distance in px, not a tile count,
    /// so it holds its feel as icon size and spacing change.
    #[serde(default = "default_falloff_radius")]
    pub falloff_radius: f64,
    #[serde(default = "default_tile_gap")]
    pub tile_gap: f64,
    #[serde(default = "default_side_padding")]
    pub side_padding: f64,
    #[serde(default = "default_top_padding")]
    pub top_padding: f64,
    #[serde(default = "default_bottom_padding")]
    pub bottom_padding: f64,
    #[serde(default = "default_indicator_size")]
    pub indicator_size: f64,
    #[serde(default = "default_indicator_offset")]
    pub indicator_offset: f64,
    #[serde(default = "default_floating_margin")]
    pub floating_margin: f64,
    #[serde(default = "default_reserved_top_clearance")]
    pub reserved_top_clearance: f64,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LayoutSettingsPatch {
    #[serde(default)]
    pub icon_size: Option<f64>,
    #[serde(default)]
    pub auto_fit_icons: Option<bool>,
    #[serde(default)]
    pub max_zoom: Option<f64>,
    #[serde(default)]
    pub falloff_radius: Option<f64>,
    #[serde(default)]
    pub tile_gap: Option<f64>,
    #[serde(default)]
    pub side_padding: Option<f64>,
    #[serde(default)]
    pub top_padding: Option<f64>,
    #[serde(default)]
    pub bottom_padding: Option<f64>,
    #[serde(default)]
    pub indicator_size: Option<f64>,
    #[serde(default)]
    pub indicator_offset: Option<f64>,
    #[serde(default)]
    pub floating_margin: Option<f64>,
    #[serde(default)]
    pub reserved_top_clearance: Option<f64>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct BehaviorSettings {
    #[serde(default)]
    pub launch_animation: LaunchAnimation,
    #[serde(default = "default_hover_delay_ms")]
    pub hover_delay_ms: u32,
    #[serde(default = "default_thumbnail_dwell_ms")]
    pub thumbnail_dwell_ms: u32,
    #[serde(default = "default_thumbnail_grace_ms")]
    pub thumbnail_grace_ms: u32,
    #[serde(default = "default_tooltip_enabled")]
    pub tooltip_enabled: bool,
    /// Extra vertical distance between the icons and the tooltip, relative
    /// to the host's fixed 10px baseline. Positive moves the tooltip up.
    #[serde(default)]
    pub tooltip_offset_px: i32,
    /// Only surface windows from the current virtual desktop. Pinned tiles
    /// always keep their slot; off (default) shows every desktop's windows.
    #[serde(default)]
    pub current_desktop_only: bool,
    /// Window-management visibility policy. This is independent from
    /// `dock_mode`, which only controls floating versus flush presentation.
    #[serde(default)]
    pub visibility: DockVisibilitySettings,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BehaviorSettingsPatch {
    #[serde(default)]
    pub launch_animation: Option<LaunchAnimation>,
    #[serde(default)]
    pub hover_delay_ms: Option<u32>,
    #[serde(default)]
    pub thumbnail_dwell_ms: Option<u32>,
    #[serde(default)]
    pub thumbnail_grace_ms: Option<u32>,
    #[serde(default)]
    pub tooltip_enabled: Option<bool>,
    #[serde(default)]
    pub tooltip_offset_px: Option<i32>,
    #[serde(default)]
    pub current_desktop_only: Option<bool>,
    #[serde(default)]
    pub visibility: Option<DockVisibilitySettingsPatch>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct DockVisibilitySettings {
    #[serde(default)]
    pub mode: VisibilityMode,
    /// Width of the centred bottom-edge activation strip.
    #[serde(default = "default_edge_span_px")]
    pub edge_span_px: u32,
    /// Ignore `edge_span_px` and track the dock plate's current width.
    #[serde(default)]
    pub edge_span_dynamic: bool,
    /// Height of the activation strip measured upward from the screen edge.
    #[serde(default = "default_edge_sensitivity_px")]
    pub edge_sensitivity_px: u32,
    #[serde(default = "default_reveal_delay_ms")]
    pub reveal_delay_ms: u32,
    #[serde(default = "default_hide_delay_ms")]
    pub hide_delay_ms: u32,
    /// Extra clearance around the dock used for obstruction detection.
    #[serde(default = "default_dodge_gap_px")]
    pub dodge_gap_px: u32,
    #[serde(default = "default_visibility_animation_ms")]
    pub animation_ms: u32,
    /// Keep the dock revealed while the settings window is open so it acts as
    /// the live preview for the sliders.
    #[serde(default = "default_settings_reveal")]
    pub settings_reveal: bool,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DockVisibilitySettingsPatch {
    #[serde(default)]
    pub mode: Option<VisibilityMode>,
    #[serde(default)]
    pub edge_span_px: Option<u32>,
    #[serde(default)]
    pub edge_span_dynamic: Option<bool>,
    #[serde(default)]
    pub edge_sensitivity_px: Option<u32>,
    #[serde(default)]
    pub reveal_delay_ms: Option<u32>,
    #[serde(default)]
    pub hide_delay_ms: Option<u32>,
    #[serde(default)]
    pub dodge_gap_px: Option<u32>,
    #[serde(default)]
    pub animation_ms: Option<u32>,
    #[serde(default)]
    pub settings_reveal: Option<bool>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct WindowPreviewSettings {
    #[serde(default = "default_thumbnail_width")]
    pub thumbnail_width: f64,
    #[serde(default = "default_thumbnail_height")]
    pub thumbnail_height: f64,
    #[serde(default = "default_thumbnail_gap")]
    pub tile_gap: f64,
    #[serde(default = "default_thumbnail_padding")]
    pub panel_padding: f64,
    /// The popup's own glass; None wears the dock plate's ("Match dock
    /// plate"). Its `radius` and `blur_radius` are unused: the popup's corner
    /// is `corner_radius`, whichever glass it wears.
    #[serde(default)]
    pub glass: Option<PlateShapeSettings>,
    /// The popup's corner radius, its own whether or not it matches the
    /// plate: a popup this size reads oddly at the plate's radius (user,
    /// 2026-11-06).
    #[serde(default = "default_popup_corner_radius")]
    pub corner_radius: f64,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WindowPreviewSettingsPatch {
    #[serde(default)]
    pub thumbnail_width: Option<f64>,
    #[serde(default)]
    pub thumbnail_height: Option<f64>,
    #[serde(default)]
    pub tile_gap: Option<f64>,
    #[serde(default)]
    pub panel_padding: Option<f64>,
    #[serde(default)]
    pub match_plate: Option<bool>,
    #[serde(default)]
    pub glass: Option<PlateShapePatch>,
    #[serde(default)]
    pub corner_radius: Option<f64>,
}

/// What one Window previews group restores (`resetpreviewsettings`); none
/// restores the whole page, as before there were groups.
#[derive(Clone, Copy, serde::Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PreviewTarget {
    Appearance,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct MenuSettings {
    #[serde(default)]
    pub arrows: bool,
    #[serde(default = "default_true")]
    pub media_controls: bool,
    #[serde(default = "default_true")]
    pub places_and_devices: bool,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct SettingsWindowSettings {
    #[serde(default = "default_settings_width")]
    pub width: i32,
    #[serde(default = "default_settings_height")]
    pub height: i32,
}

impl SettingsWindowSettings {
    pub fn normalize(&mut self) {
        self.width = self.width.clamp(
            crate::settings_surface::MIN_WIDTH,
            crate::settings_surface::MAX_WIDTH,
        );
        self.height = self.height.clamp(
            crate::settings_surface::MIN_HEIGHT,
            crate::settings_surface::MAX_HEIGHT,
        );
    }

    pub fn set(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
        self.normalize();
    }
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FilesMenuSettingsPatch {
    #[serde(default)]
    pub arrows: Option<bool>,
    #[serde(default)]
    pub recent_enabled: Option<bool>,
    #[serde(default)]
    pub recent_limit: Option<u8>,
    #[serde(default)]
    pub media_controls: Option<bool>,
    #[serde(default)]
    pub places_and_devices: Option<bool>,
}

/// Sparse, typed Settings-UI patch. Missing groups and fields retain their
/// canonical value; the complete result is always normalized by the host.
#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SurfaceSettingsPatch {
    #[serde(default)]
    pub plate: Option<PlateShapePatch>,
    #[serde(default)]
    pub tooltip: Option<TooltipShapePatch>,
    #[serde(default)]
    pub icon_shadow: Option<IconShadowPatch>,
    #[serde(default)]
    pub counter_badge: Option<CounterBadgePatch>,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PlateShapePatch {
    #[serde(default)]
    pub radius: Option<f64>,
    #[serde(default)]
    pub blur_radius: Option<f64>,
    #[serde(default)]
    pub k: Option<f64>,
    #[serde(default)]
    pub background_color: Option<String>,
    #[serde(default)]
    pub background_opacity: Option<f64>,
    #[serde(default)]
    pub outline_style: Option<String>,
    #[serde(default)]
    pub outer_outline_color: Option<String>,
    #[serde(default)]
    pub inner_outline_color: Option<String>,
    #[serde(default)]
    pub glass_deep_depth: Option<f64>,
    #[serde(default)]
    pub glass_deep_light: Option<f64>,
    #[serde(default)]
    pub glass_rim_depth: Option<f64>,
    #[serde(default)]
    pub glass_rim_light: Option<f64>,
    #[serde(default)]
    pub glass_outer_width: Option<f64>,
    #[serde(default)]
    pub glass_outer_opacity: Option<f64>,
    #[serde(default)]
    pub glass_outer_plus_darker: Option<bool>,
    #[serde(default)]
    pub glass_outer_center_strength: Option<f64>,
    #[serde(default)]
    pub glass_outer_corner_reach: Option<f64>,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TooltipShapePatch {
    #[serde(default)]
    pub radius: Option<f64>,
    #[serde(default)]
    pub glass_radius: Option<f64>,
    #[serde(default)]
    pub k: Option<f64>,
    #[serde(default)]
    pub background_color: Option<String>,
    #[serde(default)]
    pub background_opacity: Option<f64>,
    #[serde(default)]
    pub outline_style: Option<String>,
    #[serde(default)]
    pub outer_outline_color: Option<String>,
    #[serde(default)]
    pub inner_outline_color: Option<String>,
    #[serde(default)]
    pub glass_deep_depth: Option<f64>,
    #[serde(default)]
    pub glass_deep_light: Option<f64>,
    #[serde(default)]
    pub glass_rim_depth: Option<f64>,
    #[serde(default)]
    pub glass_rim_light: Option<f64>,
    #[serde(default)]
    pub glass_outer_width: Option<f64>,
    #[serde(default)]
    pub glass_outer_opacity: Option<f64>,
    #[serde(default)]
    pub glass_outer_plus_darker: Option<bool>,
    #[serde(default)]
    pub glass_outer_center_strength: Option<f64>,
    #[serde(default)]
    pub glass_outer_corner_reach: Option<f64>,
    #[serde(default)]
    pub arrow_height: Option<f64>,
    #[serde(default)]
    pub arrow_half: Option<f64>,
    #[serde(default)]
    pub shoulder: Option<f64>,
    #[serde(default)]
    pub tip_radius: Option<f64>,
    #[serde(default)]
    pub inset: Option<f64>,
    #[serde(default)]
    pub feather: Option<f64>,
    #[serde(default)]
    pub padding_x: Option<f64>,
    #[serde(default)]
    pub padding_y: Option<f64>,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct IconShadowPatch {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub key_offset_y: Option<f64>,
    #[serde(default)]
    pub key_blur: Option<f64>,
    #[serde(default)]
    pub key_opacity: Option<f64>,
    #[serde(default)]
    pub ambient_offset_y: Option<f64>,
    #[serde(default)]
    pub ambient_blur: Option<f64>,
    #[serde(default)]
    pub ambient_opacity: Option<f64>,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CounterBadgePatch {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub label: Option<CounterBadgeLabel>,
    #[serde(default)]
    pub size: Option<f64>,
    #[serde(default)]
    pub font_size: Option<f64>,
    #[serde(default)]
    pub asterisk_size: Option<f64>,
    #[serde(default)]
    pub background_color: Option<String>,
    #[serde(default)]
    pub text_color: Option<String>,
    #[serde(default)]
    pub outline_color: Option<String>,
}

impl SurfaceSettings {
    pub fn normalize(&mut self) {
        self.plate.normalize();
        self.tooltip.normalize();
        self.icon_shadow.normalize();
        self.counter_badge.normalize();
    }

    pub fn apply_patch(&mut self, patch: &SurfaceSettingsPatch) {
        if let Some(plate) = &patch.plate {
            self.plate.apply_patch(plate);
        }
        if let Some(tooltip) = &patch.tooltip {
            if let Some(value) = tooltip.radius {
                self.tooltip.radius = value;
            }
            if let Some(value) = tooltip.glass_radius {
                self.tooltip.glass_radius = value;
            }
            if let Some(value) = tooltip.k {
                self.tooltip.k = value;
            }
            if let Some(value) = &tooltip.background_color {
                self.tooltip.background_color = value.clone();
            }
            if let Some(value) = tooltip.background_opacity {
                self.tooltip.background_opacity = value;
            }
            if let Some(value) = &tooltip.outline_style {
                self.tooltip.outline_style = value.clone();
            }
            if let Some(value) = &tooltip.outer_outline_color {
                self.tooltip.outer_outline_color = value.clone();
            }
            if let Some(value) = &tooltip.inner_outline_color {
                self.tooltip.inner_outline_color = value.clone();
            }
            if let Some(value) = tooltip.glass_deep_depth {
                self.tooltip.glass_deep_depth = value;
            }
            if let Some(value) = tooltip.glass_deep_light {
                self.tooltip.glass_deep_light = value;
            }
            if let Some(value) = tooltip.glass_rim_depth {
                self.tooltip.glass_rim_depth = value;
            }
            if let Some(value) = tooltip.glass_rim_light {
                self.tooltip.glass_rim_light = value;
            }
            if let Some(value) = tooltip.glass_outer_width {
                self.tooltip.glass_outer_width = value;
            }
            if let Some(value) = tooltip.glass_outer_opacity {
                self.tooltip.glass_outer_opacity = value;
            }
            if let Some(value) = tooltip.glass_outer_plus_darker {
                self.tooltip.glass_outer_plus_darker = value;
            }
            if let Some(value) = tooltip.glass_outer_center_strength {
                self.tooltip.glass_outer_center_strength = value;
            }
            if let Some(value) = tooltip.glass_outer_corner_reach {
                self.tooltip.glass_outer_corner_reach = value;
            }
            if let Some(value) = tooltip.arrow_height {
                self.tooltip.arrow_height = value;
            }
            if let Some(value) = tooltip.arrow_half {
                self.tooltip.arrow_half = value;
            }
            if let Some(value) = tooltip.shoulder {
                self.tooltip.shoulder = value;
            }
            if let Some(value) = tooltip.tip_radius {
                self.tooltip.tip_radius = value;
            }
            if let Some(value) = tooltip.inset {
                self.tooltip.inset = value;
            }
            if let Some(value) = tooltip.feather {
                self.tooltip.feather = value;
            }
            if let Some(value) = tooltip.padding_x {
                self.tooltip.padding_x = value;
            }
            if let Some(value) = tooltip.padding_y {
                self.tooltip.padding_y = value;
            }
        }
        if let Some(icon_shadow) = &patch.icon_shadow {
            self.icon_shadow.apply_patch(icon_shadow);
        }
        if let Some(counter_badge) = &patch.counter_badge {
            self.counter_badge.apply_patch(counter_badge);
        }
        self.normalize();
    }
}

impl PlateShapeSettings {
    /// Sparse update; the caller normalizes the complete result.
    pub fn apply_patch(&mut self, patch: &PlateShapePatch) {
        if let Some(value) = patch.radius {
            self.radius = value;
        }
        if let Some(value) = patch.blur_radius {
            self.blur_radius = value;
        }
        if let Some(value) = patch.k {
            self.k = value;
        }
        if let Some(value) = &patch.background_color {
            self.background_color = value.clone();
        }
        if let Some(value) = patch.background_opacity {
            self.background_opacity = value;
        }
        if let Some(value) = &patch.outline_style {
            self.outline_style = value.clone();
        }
        if let Some(value) = &patch.outer_outline_color {
            self.outer_outline_color = value.clone();
        }
        if let Some(value) = &patch.inner_outline_color {
            self.inner_outline_color = value.clone();
        }
        if let Some(value) = patch.glass_deep_depth {
            self.glass_deep_depth = value;
        }
        if let Some(value) = patch.glass_deep_light {
            self.glass_deep_light = value;
        }
        if let Some(value) = patch.glass_rim_depth {
            self.glass_rim_depth = value;
        }
        if let Some(value) = patch.glass_rim_light {
            self.glass_rim_light = value;
        }
        if let Some(value) = patch.glass_outer_width {
            self.glass_outer_width = value;
        }
        if let Some(value) = patch.glass_outer_opacity {
            self.glass_outer_opacity = value;
        }
        if let Some(value) = patch.glass_outer_plus_darker {
            self.glass_outer_plus_darker = value;
        }
        if let Some(value) = patch.glass_outer_center_strength {
            self.glass_outer_center_strength = value;
        }
        if let Some(value) = patch.glass_outer_corner_reach {
            self.glass_outer_corner_reach = value;
        }
    }

    pub fn normalize(&mut self) {
        self.radius = finite_or(self.radius, default_plate_radius()).clamp(1.0, 64.0);
        self.blur_radius =
            finite_or(self.blur_radius, default_plate_blur_radius()).clamp(1.0, 64.0);
        self.k = finite_or(self.k, default_plate_k()).clamp(0.552_284_749_8, 0.95);
        self.background_color =
            normalize_hex_color(&self.background_color, &default_plate_background_color());
        self.background_opacity =
            finite_or(self.background_opacity, default_plate_background_opacity()).clamp(0.0, 1.0);
        self.outline_style = normalized_plate_outline_style(&self.outline_style);
        self.outer_outline_color = normalize_hex_color(
            &self.outer_outline_color,
            &default_plate_outer_outline_color(),
        );
        self.inner_outline_color = normalize_hex_color(
            &self.inner_outline_color,
            &default_plate_inner_outline_color(),
        );
        self.glass_deep_depth =
            finite_or(self.glass_deep_depth, default_glass_deep_depth()).clamp(0.0, 64.0);
        self.glass_deep_light =
            finite_or(self.glass_deep_light, default_glass_deep_light()).clamp(0.0, 1.0);
        self.glass_rim_depth =
            finite_or(self.glass_rim_depth, default_glass_rim_depth()).clamp(0.0, 12.0);
        self.glass_rim_light =
            finite_or(self.glass_rim_light, default_glass_rim_light()).clamp(0.0, 1.0);
        self.glass_outer_width =
            finite_or(self.glass_outer_width, default_glass_outer_width()).clamp(0.25, 3.0);
        self.glass_outer_opacity =
            finite_or(self.glass_outer_opacity, default_glass_outer_opacity()).clamp(0.0, 1.0);
        self.glass_outer_center_strength = finite_or(
            self.glass_outer_center_strength,
            default_glass_outer_center_strength(),
        )
        .clamp(0.0, 1.0);
        self.glass_outer_corner_reach = finite_or(
            self.glass_outer_corner_reach,
            default_glass_outer_corner_reach(),
        )
        .clamp(0.0, 1.0);
    }

    /// Superellipse exponent whose midpoint matches the configured cubic.
    pub fn squircle_exponent(&self) -> f64 {
        let midpoint = 0.5 + 0.375 * self.k;
        -std::f64::consts::LN_2 / midpoint.ln()
    }

    /// The blur boundary follows the outermost painted outline edge. Dual's
    /// dark stroke reaches the surface boundary; Glass is inset by half of its
    /// configurable stroke width.
    pub fn blur_mask_inset(&self) -> f64 {
        if self.outline_style == "glass" {
            self.glass_outer_width / 2.0
        } else {
            0.0
        }
    }

    pub fn background_rgb(&self) -> (f64, f64, f64) {
        color_rgb(&self.background_color).unwrap_or((0.0, 0.0, 0.0))
    }

    pub fn outer_outline_rgb(&self) -> (f64, f64, f64) {
        color_rgb(&self.outer_outline_color).unwrap_or((
            0x12 as f64 / 255.0,
            0x12 as f64 / 255.0,
            0x12 as f64 / 255.0,
        ))
    }

    pub fn inner_outline_rgb(&self) -> (f64, f64, f64) {
        color_rgb(&self.inner_outline_color).unwrap_or((1.0, 1.0, 1.0))
    }
}

impl TooltipShapeSettings {
    pub fn normalize(&mut self) {
        self.radius = finite_or(self.radius, default_tooltip_radius()).clamp(0.5, 32.0);
        self.glass_radius = finite_or(self.glass_radius, default_tooltip_glass_radius())
            .clamp(0.5, 32.0);
        self.k = finite_or(self.k, default_tooltip_k()).clamp(0.552_284_749_8, 0.95);
        self.background_color = normalize_hex_color(
            &self.background_color,
            &default_tooltip_background_color(),
        );
        self.background_opacity = finite_or(
            self.background_opacity,
            default_tooltip_background_opacity(),
        )
        .clamp(0.0, 1.0);
        self.outline_style = normalized_plate_outline_style(&self.outline_style);
        self.outer_outline_color = normalize_hex_color(
            &self.outer_outline_color,
            &default_tooltip_outer_outline_color(),
        );
        self.inner_outline_color = normalize_hex_color(
            &self.inner_outline_color,
            &default_tooltip_inner_outline_color(),
        );
        self.glass_deep_depth = finite_or(
            self.glass_deep_depth,
            default_tooltip_glass_deep_depth(),
        )
        .clamp(0.0, 64.0);
        self.glass_deep_light = finite_or(
            self.glass_deep_light,
            default_tooltip_glass_deep_light(),
        )
        .clamp(0.0, 1.0);
        self.glass_rim_depth = finite_or(
            self.glass_rim_depth,
            default_tooltip_glass_rim_depth(),
        )
        .clamp(0.0, 12.0);
        self.glass_rim_light = finite_or(
            self.glass_rim_light,
            default_tooltip_glass_rim_light(),
        )
        .clamp(0.0, 1.0);
        self.glass_outer_width = finite_or(
            self.glass_outer_width,
            default_tooltip_glass_outer_width(),
        )
        .clamp(0.25, 3.0);
        self.glass_outer_opacity = finite_or(
            self.glass_outer_opacity,
            default_tooltip_glass_outer_opacity(),
        )
        .clamp(0.0, 1.0);
        self.glass_outer_center_strength = finite_or(
            self.glass_outer_center_strength,
            default_tooltip_glass_outer_center_strength(),
        )
        .clamp(0.0, 1.0);
        self.glass_outer_corner_reach = finite_or(
            self.glass_outer_corner_reach,
            default_tooltip_glass_outer_corner_reach(),
        )
        .clamp(0.0, 1.0);
        self.arrow_height =
            finite_or(self.arrow_height, default_tooltip_arrow_height()).clamp(0.0, 32.0);
        self.arrow_half = finite_or(self.arrow_half, default_tooltip_arrow_half()).clamp(0.5, 32.0);
        self.shoulder = finite_or(self.shoulder, default_tooltip_shoulder()).clamp(0.0, 32.0);
        self.tip_radius = finite_or(self.tip_radius, default_tooltip_tip_radius()).clamp(0.0, 32.0);
        self.inset = finite_or(self.inset, default_tooltip_inset()).clamp(0.0, 8.0);
        self.feather = finite_or(self.feather, default_tooltip_feather()).clamp(0.25, 4.0);
        self.padding_x = pixel_metric(self.padding_x, default_tooltip_padding_x(), 0.0, 48.0);
        self.padding_y = pixel_metric(self.padding_y, default_tooltip_padding_y(), 0.0, 24.0);
    }

    /// Superellipse exponent whose midpoint matches the configured cubic.
    /// A value of 2 tells Better Blur to keep Dual's rounded-rectangle body.
    pub fn squircle_exponent(&self) -> f64 {
        if self.outline_style != "glass" {
            return 2.0;
        }
        let midpoint = 0.5 + 0.375 * self.k;
        -std::f64::consts::LN_2 / midpoint.ln()
    }

    pub fn effective_radius(&self) -> f64 {
        if self.outline_style == "glass" {
            self.glass_radius
        } else {
            self.radius
        }
    }

    pub fn background_rgb(&self) -> (f64, f64, f64) {
        color_rgb(&self.background_color).unwrap_or((5.0 / 255.0, 5.0 / 255.0, 5.0 / 255.0))
    }

    pub fn outer_outline_rgb(&self) -> (f64, f64, f64) {
        color_rgb(&self.outer_outline_color).unwrap_or((
            0x12 as f64 / 255.0,
            0x12 as f64 / 255.0,
            0x12 as f64 / 255.0,
        ))
    }

    pub fn inner_outline_rgb(&self) -> (f64, f64, f64) {
        color_rgb(&self.inner_outline_color).unwrap_or((1.0, 1.0, 1.0))
    }
}

impl IconShadowSettings {
    pub fn normalize(&mut self) {
        self.color = normalize_hex_color(&self.color, &default_icon_shadow_color());
        self.key_offset_y = pixel_metric(
            self.key_offset_y,
            default_icon_shadow_key_offset_y(),
            -16.0,
            24.0,
        );
        self.key_blur = pixel_metric(self.key_blur, default_icon_shadow_key_blur(), 0.0, 32.0);
        self.key_opacity =
            finite_or(self.key_opacity, default_icon_shadow_key_opacity()).clamp(0.0, 1.0);
        self.ambient_offset_y = pixel_metric(
            self.ambient_offset_y,
            default_icon_shadow_ambient_offset_y(),
            -16.0,
            24.0,
        );
        self.ambient_blur = pixel_metric(
            self.ambient_blur,
            default_icon_shadow_ambient_blur(),
            0.0,
            32.0,
        );
        self.ambient_opacity =
            finite_or(self.ambient_opacity, default_icon_shadow_ambient_opacity()).clamp(0.0, 1.0);
    }

    pub fn apply_patch(&mut self, patch: &IconShadowPatch) {
        if let Some(value) = patch.enabled {
            self.enabled = value;
        }
        if let Some(value) = &patch.color {
            self.color = value.clone();
        }
        if let Some(value) = patch.key_offset_y {
            self.key_offset_y = value;
        }
        if let Some(value) = patch.key_blur {
            self.key_blur = value;
        }
        if let Some(value) = patch.key_opacity {
            self.key_opacity = value;
        }
        if let Some(value) = patch.ambient_offset_y {
            self.ambient_offset_y = value;
        }
        if let Some(value) = patch.ambient_blur {
            self.ambient_blur = value;
        }
        if let Some(value) = patch.ambient_opacity {
            self.ambient_opacity = value;
        }
        self.normalize();
    }
}

impl CounterBadgeSettings {
    pub fn normalize(&mut self) {
        self.size = pixel_metric(self.size, default_counter_badge_size(), 16.0, 36.0);
        // Type is capped by the pill it sits in, so the ceiling tracks `size` --
        // and is itself floored at the 9px minimum, or a small enough badge would
        // hand f64::clamp a max below its min and panic.
        self.font_size = pixel_metric(
            self.font_size,
            default_counter_badge_font_size(),
            9.0,
            (self.size - 4.0).clamp(9.0, 18.0),
        );
        // The SVG has its own pixel box, independent of digit typography. Leave
        // room for the circular badge's border instead of widening it to fit.
        self.asterisk_size = pixel_metric(
            self.asterisk_size,
            default_counter_badge_asterisk_size(),
            6.0,
            self.size - 4.0,
        );
        self.background_color = normalize_hex_color(
            &self.background_color,
            &default_counter_badge_background_color(),
        );
        self.text_color =
            normalize_hex_color(&self.text_color, &default_counter_badge_text_color());
        self.outline_color = normalize_hex_color(
            &self.outline_color,
            &default_counter_badge_outline_color(),
        );
    }

    pub fn apply_patch(&mut self, patch: &CounterBadgePatch) {
        if let Some(value) = patch.enabled {
            self.enabled = value;
        }
        if let Some(value) = patch.label {
            self.label = value;
        }
        if let Some(value) = patch.size {
            self.size = value;
        }
        if let Some(value) = patch.font_size {
            self.font_size = value;
        }
        if let Some(value) = patch.asterisk_size {
            self.asterisk_size = value;
        }
        if let Some(value) = &patch.background_color {
            self.background_color = value.clone();
        }
        if let Some(value) = &patch.text_color {
            self.text_color = value.clone();
        }
        if let Some(value) = &patch.outline_color {
            self.outline_color = value.clone();
        }
        self.normalize();
    }
}

impl LayoutSettings {
    pub fn normalize(&mut self) {
        self.icon_size = pixel_metric(self.icon_size, default_icon_size(), 24.0, 96.0);
        self.max_zoom = finite_or(self.max_zoom, default_max_zoom()).clamp(1.0, 2.5);
        self.falloff_radius =
            pixel_metric(self.falloff_radius, default_falloff_radius(), 40.0, 400.0);
        self.tile_gap = pixel_metric(self.tile_gap, default_tile_gap(), 0.0, 48.0);
        self.side_padding = pixel_metric(self.side_padding, default_side_padding(), 0.0, 64.0);
        self.top_padding = pixel_metric(self.top_padding, default_top_padding(), 0.0, 64.0);
        self.bottom_padding =
            pixel_metric(self.bottom_padding, default_bottom_padding(), 4.0, 64.0);
        self.indicator_size = pixel_metric(
            self.indicator_size,
            default_indicator_size(),
            2.0,
            self.bottom_padding.min(12.0),
        );
        self.indicator_offset = pixel_metric(
            self.indicator_offset,
            default_indicator_offset(),
            0.0,
            (self.bottom_padding - self.indicator_size).max(0.0),
        );
        self.floating_margin =
            pixel_metric(self.floating_margin, default_floating_margin(), 0.0, 48.0);
        self.reserved_top_clearance = pixel_metric(
            self.reserved_top_clearance,
            default_reserved_top_clearance(),
            0.0,
            48.0,
        );
    }

    pub fn apply_patch(&mut self, patch: &LayoutSettingsPatch) {
        if let Some(value) = patch.icon_size {
            self.icon_size = value;
        }
        if let Some(value) = patch.auto_fit_icons {
            self.auto_fit_icons = value;
        }
        if let Some(value) = patch.max_zoom {
            self.max_zoom = value;
        }
        if let Some(value) = patch.falloff_radius {
            self.falloff_radius = value;
        }
        if let Some(value) = patch.tile_gap {
            self.tile_gap = value;
        }
        if let Some(value) = patch.side_padding {
            self.side_padding = value;
        }
        if let Some(value) = patch.top_padding {
            self.top_padding = value;
        }
        if let Some(value) = patch.bottom_padding {
            self.bottom_padding = value;
        }
        if let Some(value) = patch.indicator_size {
            self.indicator_size = value;
        }
        if let Some(value) = patch.indicator_offset {
            self.indicator_offset = value;
        }
        if let Some(value) = patch.floating_margin {
            self.floating_margin = value;
        }
        if let Some(value) = patch.reserved_top_clearance {
            self.reserved_top_clearance = value;
        }
        self.normalize();
    }
}

impl BehaviorSettings {
    pub fn normalize(&mut self) {
        self.hover_delay_ms = self.hover_delay_ms.min(500);
        self.thumbnail_dwell_ms = self.thumbnail_dwell_ms.min(1_500);
        self.thumbnail_grace_ms = self.thumbnail_grace_ms.min(1_000);
        self.tooltip_offset_px = self.tooltip_offset_px.clamp(-16, 48);
        self.visibility.normalize();
    }

    pub fn apply_patch(&mut self, patch: &BehaviorSettingsPatch) {
        if let Some(value) = patch.launch_animation {
            self.launch_animation = value;
        }
        if let Some(value) = patch.hover_delay_ms {
            self.hover_delay_ms = value;
        }
        if let Some(value) = patch.thumbnail_dwell_ms {
            self.thumbnail_dwell_ms = value;
        }
        if let Some(value) = patch.thumbnail_grace_ms {
            self.thumbnail_grace_ms = value;
        }
        if let Some(value) = patch.tooltip_enabled {
            self.tooltip_enabled = value;
        }
        if let Some(value) = patch.tooltip_offset_px {
            self.tooltip_offset_px = value;
        }
        if let Some(value) = patch.current_desktop_only {
            self.current_desktop_only = value;
        }
        if let Some(visibility) = &patch.visibility {
            self.visibility.apply_patch(visibility);
        }
        self.normalize();
    }
}

impl DockVisibilitySettings {
    pub fn normalize(&mut self) {
        self.edge_span_px = self.edge_span_px.clamp(64, 8_192);
        self.edge_sensitivity_px = self.edge_sensitivity_px.clamp(1, 64);
        self.reveal_delay_ms = self.reveal_delay_ms.min(2_000);
        self.hide_delay_ms = self.hide_delay_ms.min(5_000);
        self.dodge_gap_px = self.dodge_gap_px.min(64);
        self.animation_ms = self.animation_ms.min(1_000);
    }

    pub fn apply_patch(&mut self, patch: &DockVisibilitySettingsPatch) {
        if let Some(value) = patch.mode {
            self.mode = value;
        }
        if let Some(value) = patch.edge_span_px {
            self.edge_span_px = value;
        }
        if let Some(value) = patch.edge_span_dynamic {
            self.edge_span_dynamic = value;
        }
        if let Some(value) = patch.edge_sensitivity_px {
            self.edge_sensitivity_px = value;
        }
        if let Some(value) = patch.reveal_delay_ms {
            self.reveal_delay_ms = value;
        }
        if let Some(value) = patch.hide_delay_ms {
            self.hide_delay_ms = value;
        }
        if let Some(value) = patch.dodge_gap_px {
            self.dodge_gap_px = value;
        }
        if let Some(value) = patch.animation_ms {
            self.animation_ms = value;
        }
        if let Some(value) = patch.settings_reveal {
            self.settings_reveal = value;
        }
        self.normalize();
    }

    pub fn reserves_space(&self) -> bool {
        self.mode.reserves_space()
    }

    pub fn can_hide(&self) -> bool {
        self.mode.can_hide()
    }
}

impl WindowPreviewSettings {
    pub fn normalize(&mut self) {
        self.thumbnail_width = pixel_metric(
            self.thumbnail_width,
            default_thumbnail_width(),
            180.0,
            420.0,
        );
        self.thumbnail_height = pixel_metric(
            self.thumbnail_height,
            default_thumbnail_height(),
            100.0,
            280.0,
        );
        self.tile_gap = pixel_metric(self.tile_gap, default_thumbnail_gap(), 0.0, 40.0);
        self.panel_padding =
            pixel_metric(self.panel_padding, default_thumbnail_padding(), 4.0, 32.0);
        if let Some(glass) = &mut self.glass {
            glass.normalize();
        }
        // The painter's own ceiling (stacks/native tooltippaint.cpp
        // `Shape::normalized`), so blur and paint agree on the corner.
        self.corner_radius =
            finite_or(self.corner_radius, default_popup_corner_radius()).clamp(1.0, 32.0);
    }

    /// The glass the popup wears: its own, or the dock plate's. Its corner is
    /// always `corner_radius`.
    pub fn popup_glass<'a>(&'a self, plate: &'a PlateShapeSettings) -> &'a PlateShapeSettings {
        self.glass.as_ref().unwrap_or(plate)
    }

    /// Sparse update. Leaving "Match dock plate" starts the popup's own glass
    /// from the plate's current values, so nothing changes until it is
    /// edited; returning to it drops the copy. Glass fields apply only to an
    /// own copy (as the Grid's, `StackSettings::apply_patch`).
    pub fn apply_patch(&mut self, patch: &WindowPreviewSettingsPatch, plate: &PlateShapeSettings) {
        if let Some(value) = patch.thumbnail_width {
            self.thumbnail_width = value;
        }
        if let Some(value) = patch.thumbnail_height {
            self.thumbnail_height = value;
        }
        if let Some(value) = patch.tile_gap {
            self.tile_gap = value;
        }
        if let Some(value) = patch.panel_padding {
            self.panel_padding = value;
        }
        match patch.match_plate {
            Some(true) => self.glass = None,
            Some(false) if self.glass.is_none() => self.glass = Some(plate.clone()),
            _ => {}
        }
        if let (Some(glass), Some(changes)) = (&mut self.glass, &patch.glass) {
            glass.apply_patch(changes);
        }
        if let Some(value) = patch.corner_radius {
            self.corner_radius = value;
        }
        self.normalize();
    }

    /// Restore one group from the baseline.
    pub fn reset(&mut self, target: PreviewTarget, baseline: &WindowPreviewSettings) {
        match target {
            PreviewTarget::Appearance => {
                self.glass = baseline.glass.clone();
                self.corner_radius = baseline.corner_radius;
            }
        }
        self.normalize();
    }
}

impl MenuSettings {
    pub fn apply_patch(&mut self, patch: &FilesMenuSettingsPatch) {
        if let Some(value) = patch.arrows {
            self.arrows = value;
        }
        if let Some(value) = patch.media_controls {
            self.media_controls = value;
        }
        if let Some(value) = patch.places_and_devices {
            self.places_and_devices = value;
        }
    }
}

impl Config {
    pub fn apply_files_menu_patch(&mut self, patch: &FilesMenuSettingsPatch) {
        if let Some(value) = patch.recent_enabled {
            self.recent_files.enabled = value;
        }
        if let Some(value) = patch.recent_limit {
            self.recent_files.limit = value;
        }
        self.recent_files.normalize();
        self.menus.apply_patch(patch);
    }
}

impl Default for SurfaceSettings {
    fn default() -> Self {
        Self {
            plate: PlateShapeSettings::default(),
            tooltip: TooltipShapeSettings::default(),
            icon_shadow: IconShadowSettings::default(),
            counter_badge: CounterBadgeSettings::default(),
        }
    }
}

impl Default for PlateShapeSettings {
    fn default() -> Self {
        Self {
            radius: default_plate_radius(),
            blur_radius: default_plate_blur_radius(),
            k: default_plate_k(),
            background_color: default_plate_background_color(),
            background_opacity: default_plate_background_opacity(),
            outline_style: default_plate_outline_style(),
            outer_outline_color: default_plate_outer_outline_color(),
            inner_outline_color: default_plate_inner_outline_color(),
            glass_deep_depth: default_glass_deep_depth(),
            glass_deep_light: default_glass_deep_light(),
            glass_rim_depth: default_glass_rim_depth(),
            glass_rim_light: default_glass_rim_light(),
            glass_outer_width: default_glass_outer_width(),
            glass_outer_opacity: default_glass_outer_opacity(),
            glass_outer_plus_darker: default_glass_outer_plus_darker(),
            glass_outer_center_strength: default_glass_outer_center_strength(),
            glass_outer_corner_reach: default_glass_outer_corner_reach(),
        }
    }
}

impl Default for TooltipShapeSettings {
    fn default() -> Self {
        Self {
            radius: default_tooltip_radius(),
            glass_radius: default_tooltip_glass_radius(),
            k: default_tooltip_k(),
            background_color: default_tooltip_background_color(),
            background_opacity: default_tooltip_background_opacity(),
            outline_style: default_plate_outline_style(),
            outer_outline_color: default_tooltip_outer_outline_color(),
            inner_outline_color: default_tooltip_inner_outline_color(),
            glass_deep_depth: default_tooltip_glass_deep_depth(),
            glass_deep_light: default_tooltip_glass_deep_light(),
            glass_rim_depth: default_tooltip_glass_rim_depth(),
            glass_rim_light: default_tooltip_glass_rim_light(),
            glass_outer_width: default_tooltip_glass_outer_width(),
            glass_outer_opacity: default_tooltip_glass_outer_opacity(),
            glass_outer_plus_darker: default_tooltip_glass_outer_plus_darker(),
            glass_outer_center_strength: default_tooltip_glass_outer_center_strength(),
            glass_outer_corner_reach: default_tooltip_glass_outer_corner_reach(),
            arrow_height: default_tooltip_arrow_height(),
            arrow_half: default_tooltip_arrow_half(),
            shoulder: default_tooltip_shoulder(),
            tip_radius: default_tooltip_tip_radius(),
            inset: default_tooltip_inset(),
            feather: default_tooltip_feather(),
            padding_x: default_tooltip_padding_x(),
            padding_y: default_tooltip_padding_y(),
        }
    }
}

impl Default for IconShadowSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            color: default_icon_shadow_color(),
            key_offset_y: default_icon_shadow_key_offset_y(),
            key_blur: default_icon_shadow_key_blur(),
            key_opacity: default_icon_shadow_key_opacity(),
            ambient_offset_y: default_icon_shadow_ambient_offset_y(),
            ambient_blur: default_icon_shadow_ambient_blur(),
            ambient_opacity: default_icon_shadow_ambient_opacity(),
        }
    }
}

impl Default for CounterBadgeSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            label: CounterBadgeLabel::default(),
            size: default_counter_badge_size(),
            font_size: default_counter_badge_font_size(),
            asterisk_size: default_counter_badge_asterisk_size(),
            background_color: default_counter_badge_background_color(),
            text_color: default_counter_badge_text_color(),
            outline_color: default_counter_badge_outline_color(),
        }
    }
}

impl Default for LayoutSettings {
    fn default() -> Self {
        Self {
            icon_size: default_icon_size(),
            auto_fit_icons: default_true(),
            max_zoom: default_max_zoom(),
            falloff_radius: default_falloff_radius(),
            tile_gap: default_tile_gap(),
            side_padding: default_side_padding(),
            top_padding: default_top_padding(),
            bottom_padding: default_bottom_padding(),
            indicator_size: default_indicator_size(),
            indicator_offset: default_indicator_offset(),
            floating_margin: default_floating_margin(),
            reserved_top_clearance: default_reserved_top_clearance(),
        }
    }
}

impl Default for BehaviorSettings {
    fn default() -> Self {
        Self {
            launch_animation: LaunchAnimation::default(),
            hover_delay_ms: default_hover_delay_ms(),
            thumbnail_dwell_ms: default_thumbnail_dwell_ms(),
            thumbnail_grace_ms: default_thumbnail_grace_ms(),
            tooltip_enabled: default_tooltip_enabled(),
            tooltip_offset_px: 0,
            current_desktop_only: false,
            visibility: DockVisibilitySettings::default(),
        }
    }
}

impl Default for DockVisibilitySettings {
    fn default() -> Self {
        Self {
            mode: VisibilityMode::default(),
            edge_span_px: default_edge_span_px(),
            edge_span_dynamic: false,
            edge_sensitivity_px: default_edge_sensitivity_px(),
            reveal_delay_ms: default_reveal_delay_ms(),
            hide_delay_ms: default_hide_delay_ms(),
            dodge_gap_px: default_dodge_gap_px(),
            animation_ms: default_visibility_animation_ms(),
            settings_reveal: default_settings_reveal(),
        }
    }
}

impl Default for WindowPreviewSettings {
    fn default() -> Self {
        Self {
            thumbnail_width: default_thumbnail_width(),
            thumbnail_height: default_thumbnail_height(),
            tile_gap: default_thumbnail_gap(),
            panel_padding: default_thumbnail_padding(),
            glass: None,
            corner_radius: default_popup_corner_radius(),
        }
    }
}

impl Default for MenuSettings {
    fn default() -> Self {
        Self {
            arrows: false,
            media_controls: true,
            places_and_devices: true,
        }
    }
}

impl Default for SettingsWindowSettings {
    fn default() -> Self {
        Self {
            width: default_settings_width(),
            height: default_settings_height(),
        }
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct RecentFilesConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_recent_files_limit")]
    pub limit: u8,
    /// Sparse app_id -> enabled override. Missing means inherit `enabled`.
    #[serde(default)]
    pub app_overrides: HashMap<String, bool>,
}

impl RecentFilesConfig {
    pub fn normalize(&mut self) {
        self.limit = self.limit.clamp(1, RECENT_FILES_LIMIT_MAX);
        self.app_overrides
            .retain(|app_id, _| !app_id.trim().is_empty());
    }

    pub fn enabled_for(&self, app_id: &str) -> bool {
        self.app_overrides
            .get(app_id)
            .copied()
            .unwrap_or(self.enabled)
    }
}

impl Default for RecentFilesConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            limit: default_recent_files_limit(),
            app_overrides: HashMap::new(),
        }
    }
}

impl Default for DockSettings {
    fn default() -> Self {
        let config = Config::default();
        Self::from(&config)
    }
}

impl From<&Config> for DockSettings {
    fn from(config: &Config) -> Self {
        Self {
            dock_mode: config.dock_mode,
            recent_files: config.recent_files.clone(),
            thumb_single_window: config.thumb_single_window,
            surfaces: config.surfaces.clone(),
            layout: config.layout.clone(),
            behavior: config.behavior.clone(),
            window_previews: config.window_previews.clone(),
            menus: config.menus.clone(),
            stacks: config.stacks.clone(),
        }
    }
}

impl DockSettings {
    pub fn normalize(&mut self) {
        self.recent_files.normalize();
        self.surfaces.normalize();
        self.layout.normalize();
        self.behavior.normalize();
        self.window_previews.normalize();
        self.stacks.normalize();
    }

    pub fn apply_to(&self, config: &mut Config) {
        config.dock_mode = self.dock_mode;
        config.recent_files = self.recent_files.clone();
        config.thumb_single_window = self.thumb_single_window;
        config.surfaces = self.surfaces.clone();
        config.layout = self.layout.clone();
        config.behavior = self.behavior.clone();
        config.window_previews = self.window_previews.clone();
        config.menus = self.menus.clone();
        config.stacks = self.stacks.clone();
    }
}

impl Config {
    pub fn dock_settings(&self) -> DockSettings {
        DockSettings::from(self)
    }

    pub fn normalize(&mut self) {
        self.recent_files.normalize();
        self.surfaces.normalize();
        self.layout.normalize();
        self.behavior.normalize();
        self.window_previews.normalize();
        self.stacks.normalize();
        self.settings_window.normalize();

        // Only the not-yet-migrated inline list is normalized here; presets on
        // disk are normalized as they are decoded. `active_preset` is NOT
        // pruned against the store — that would force a directory scan into
        // every config load, including the dock's, which otherwise never reads
        // a preset at all.
        self.legacy_presets.retain_mut(|preset| {
            let Some(name) = normalized_preset_name(&preset.name) else {
                return false;
            };
            preset.name = name;
            preset.settings.normalize();
            true
        });
        let mut seen = std::collections::HashSet::new();
        self.legacy_presets
            .retain(|preset| seen.insert(preset.name.to_lowercase()));
    }
}

fn finite_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

fn normalize_hex_color(value: &str, fallback: &str) -> String {
    let value = value.trim();
    if value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        value.to_ascii_uppercase()
    } else {
        fallback.to_string()
    }
}

fn color_rgb(value: &str) -> Option<(f64, f64, f64)> {
    let value = value.strip_prefix('#')?;
    if value.len() != 6 {
        return None;
    }
    let channel = |range| {
        u8::from_str_radix(&value[range], 16)
            .ok()
            .map(|v| v as f64 / 255.0)
    };
    Some((channel(0..2)?, channel(2..4)?, channel(4..6)?))
}

/// Longest preset name the Settings entry (and the import dialog) accepts.
pub const PRESET_NAME_MAX: usize = 48;

pub(crate) fn normalized_preset_name(value: &str) -> Option<String> {
    let name: String = value.trim().chars().take(PRESET_NAME_MAX).collect();
    let name = name.trim_end().to_string();
    (!name.is_empty() && !name.chars().any(char::is_control)).then_some(name)
}

fn pixel_metric(value: f64, fallback: f64, minimum: f64, maximum: f64) -> f64 {
    finite_or(value, fallback).round().clamp(minimum, maximum)
}

fn default_icon_size() -> f64 {
    50.0
}
fn default_max_zoom() -> f64 {
    1.8
}
fn default_falloff_radius() -> f64 {
    120.0
}
fn default_tile_gap() -> f64 {
    20.0
}
fn default_side_padding() -> f64 {
    16.0
}
fn default_top_padding() -> f64 {
    16.0
}
fn default_bottom_padding() -> f64 {
    16.0
}
fn default_indicator_size() -> f64 {
    6.0
}
fn default_indicator_offset() -> f64 {
    6.0
}
fn default_floating_margin() -> f64 {
    8.0
}
fn default_reserved_top_clearance() -> f64 {
    0.0
}

fn default_hover_delay_ms() -> u32 {
    0
}
fn default_thumbnail_dwell_ms() -> u32 {
    350
}
fn default_thumbnail_grace_ms() -> u32 {
    250
}

fn default_edge_span_px() -> u32 {
    640
}
fn default_edge_sensitivity_px() -> u32 {
    3
}
fn default_reveal_delay_ms() -> u32 {
    120
}
fn default_hide_delay_ms() -> u32 {
    650
}
fn default_dodge_gap_px() -> u32 {
    8
}
fn default_visibility_animation_ms() -> u32 {
    220
}
fn default_settings_reveal() -> bool {
    true
}
fn default_tooltip_enabled() -> bool {
    true
}

fn default_thumbnail_width() -> f64 {
    280.0
}
fn default_thumbnail_height() -> f64 {
    160.0
}
fn default_thumbnail_gap() -> f64 {
    16.0
}
fn default_thumbnail_padding() -> f64 {
    12.0
}
/// The radius the popup has always had (popup.qml `panel.radius`).
fn default_popup_corner_radius() -> f64 {
    10.0
}

fn default_settings_width() -> i32 {
    crate::settings_surface::DEFAULT_WIDTH
}

fn default_settings_height() -> i32 {
    crate::settings_surface::DEFAULT_HEIGHT
}

fn default_plate_radius() -> f64 {
    28.0
}
fn default_plate_blur_radius() -> f64 {
    32.0
}
fn default_plate_k() -> f64 {
    0.8
}
fn default_plate_background_color() -> String {
    "#000000".to_string()
}
fn default_plate_background_opacity() -> f64 {
    0.3
}
fn default_plate_outline_style() -> String {
    "dual".to_string()
}
fn default_plate_outer_outline_color() -> String {
    "#121212".to_string()
}
fn default_plate_inner_outline_color() -> String {
    "#FFFFFF".to_string()
}
fn default_glass_deep_depth() -> f64 {
    25.6
}
fn default_glass_deep_light() -> f64 {
    0.065_568_627_450_980_39
}
fn default_glass_rim_depth() -> f64 {
    2.4
}
fn default_glass_rim_light() -> f64 {
    0.381_490_196_078_431_35
}
fn default_glass_outer_width() -> f64 {
    1.0
}
fn default_glass_outer_opacity() -> f64 {
    0.5
}
fn default_glass_outer_plus_darker() -> bool {
    true
}
fn default_glass_outer_center_strength() -> f64 {
    0.45
}
fn default_glass_outer_corner_reach() -> f64 {
    0.30
}
fn normalized_plate_outline_style(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "glass" => "glass".to_string(),
        _ => default_plate_outline_style(),
    }
}
fn default_tooltip_radius() -> f64 {
    5.0
}
fn default_tooltip_glass_radius() -> f64 {
    12.0
}
fn default_tooltip_k() -> f64 {
    0.8
}
fn default_tooltip_background_color() -> String {
    "#050505".to_string()
}
fn default_tooltip_background_opacity() -> f64 {
    0.5
}
fn default_tooltip_outer_outline_color() -> String {
    "#121212".to_string()
}
fn default_tooltip_inner_outline_color() -> String {
    "#FFFFFF".to_string()
}
fn default_tooltip_glass_deep_depth() -> f64 {
    12.0
}
fn default_tooltip_glass_deep_light() -> f64 {
    0.055
}
fn default_tooltip_glass_rim_depth() -> f64 {
    1.8
}
fn default_tooltip_glass_rim_light() -> f64 {
    0.28
}
fn default_tooltip_glass_outer_width() -> f64 {
    1.0
}
fn default_tooltip_glass_outer_opacity() -> f64 {
    0.5
}
fn default_tooltip_glass_outer_plus_darker() -> bool {
    true
}
fn default_tooltip_glass_outer_center_strength() -> f64 {
    0.45
}
fn default_tooltip_glass_outer_corner_reach() -> f64 {
    0.30
}
fn default_tooltip_arrow_height() -> f64 {
    8.0
}
fn default_tooltip_arrow_half() -> f64 {
    6.3
}
fn default_tooltip_shoulder() -> f64 {
    4.0
}
fn default_tooltip_tip_radius() -> f64 {
    1.6
}
fn default_tooltip_inset() -> f64 {
    1.0
}
fn default_tooltip_feather() -> f64 {
    1.0
}
fn default_tooltip_padding_x() -> f64 {
    15.0
}
fn default_tooltip_padding_y() -> f64 {
    6.0
}

fn default_icon_shadow_color() -> String {
    "#000000".to_string()
}
fn default_icon_shadow_key_offset_y() -> f64 {
    7.0
}
fn default_icon_shadow_key_blur() -> f64 {
    10.0
}
fn default_icon_shadow_key_opacity() -> f64 {
    0.46
}
fn default_icon_shadow_ambient_offset_y() -> f64 {
    2.0
}
fn default_icon_shadow_ambient_blur() -> f64 {
    3.0
}
fn default_icon_shadow_ambient_opacity() -> f64 {
    0.2
}

fn default_counter_badge_size() -> f64 {
    22.0
}
fn default_counter_badge_font_size() -> f64 {
    12.0
}
fn default_counter_badge_asterisk_size() -> f64 {
    12.0
}
fn default_counter_badge_background_color() -> String {
    "#000000".to_string()
}
fn default_counter_badge_text_color() -> String {
    "#ECECEC".to_string()
}
fn default_counter_badge_outline_color() -> String {
    "#585858".to_string()
}

fn default_true() -> bool {
    true
}

fn default_recent_files_limit() -> u8 {
    RECENT_FILES_LIMIT_MAX
}

fn path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let cfg = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    std::path::PathBuf::from(cfg)
        .join("surfboard")
        .join("config.json")
}

/// The saved settings as they are, for a reader that must not change them
/// (a standalone stack): no migration, nothing written.
pub fn read() -> Config {
    let mut config: Config = std::fs::read_to_string(path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    config.normalize();
    config
}

pub fn load() -> Config {
    let mut config = read();
    // Split any inline presets into the store, then drop them from the file.
    // Done here rather than at first store access so every entry point — dock,
    // probes, snapshot dumps — leaves one consistent shape behind.
    if crate::presets::migrate_inline(&mut config) {
        save(&config);
    }
    config
}

pub fn save(config: &Config) {
    let path = path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(config) {
        // Same-directory rename is atomic: a crash cannot leave a partially
        // written JSON file behind while a slider commit is being flushed.
        let temporary = path.with_extension("json.tmp");
        if std::fs::write(&temporary, json).is_ok() {
            let _ = std::fs::rename(temporary, path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_config_gets_recent_defaults() {
        let config: Config = serde_json::from_str(r#"{"dock_mode":"docked"}"#).unwrap();
        assert!(config.recent_files.enabled);
        assert_eq!(config.recent_files.limit, 10);
        assert!(config.recent_files.app_overrides.is_empty());
        assert!(!config.thumb_single_window);
        assert_eq!(config.surfaces, SurfaceSettings::default());
        assert_eq!(config.layout, LayoutSettings::default());
        assert_eq!(config.behavior, BehaviorSettings::default());
        assert_eq!(config.window_previews, WindowPreviewSettings::default());
        assert_eq!(config.menus, MenuSettings::default());
        assert_eq!(config.settings_window, SettingsWindowSettings::default());
    }

    #[test]
    fn settings_window_restores_only_supported_normal_geometry() {
        let mut geometry = SettingsWindowSettings {
            width: 100,
            height: 9_999,
        };
        geometry.normalize();
        assert_eq!(geometry.width, crate::settings_surface::MIN_WIDTH);
        assert_eq!(geometry.height, crate::settings_surface::MAX_HEIGHT);

        geometry.set(1_120, 780);
        assert_eq!(geometry.width, 1_120);
        assert_eq!(geometry.height, 780);
    }

    #[test]
    fn window_preview_settings_are_normalized_and_patched() {
        let mut previews = WindowPreviewSettings {
            thumbnail_width: f64::NAN,
            thumbnail_height: 999.0,
            tile_gap: -4.0,
            panel_padding: 17.6,
            glass: None,
            corner_radius: f64::NAN,
        };
        previews.normalize();
        assert_eq!(previews.thumbnail_width, 280.0);
        assert_eq!(previews.thumbnail_height, 280.0);
        assert_eq!(previews.tile_gap, 0.0);
        assert_eq!(previews.panel_padding, 18.0);
        assert_eq!(previews.corner_radius, 10.0);

        previews.apply_patch(
            &WindowPreviewSettingsPatch {
                thumbnail_width: Some(333.4),
                tile_gap: Some(21.6),
                corner_radius: Some(90.0),
                ..Default::default()
            },
            &PlateShapeSettings::default(),
        );
        assert_eq!(previews.thumbnail_width, 333.0);
        assert_eq!(previews.tile_gap, 22.0);
        assert_eq!(previews.corner_radius, 32.0);
    }

    #[test]
    fn popup_glass_matches_the_plate_until_it_has_its_own() {
        // A config from before the popup had appearance settings.
        let mut previews: WindowPreviewSettings =
            serde_json::from_str(r#"{"thumbnail_width":300}"#).unwrap();
        assert_eq!(previews.glass, None);
        assert_eq!(previews.corner_radius, 10.0);
        let mut plate = PlateShapeSettings::default();
        plate.radius = 32.0;
        plate.background_opacity = 0.42;
        assert_eq!(previews.popup_glass(&plate), &plate);

        // Glass fields are ignored while matching; the radius never matches.
        let patch = |json: &str| -> WindowPreviewSettingsPatch { serde_json::from_str(json).unwrap() };
        previews.apply_patch(&patch(r#"{"glass":{"background_opacity":0.9},"corner_radius":14}"#), &plate);
        assert_eq!(previews.glass, None);
        assert_eq!(previews.corner_radius, 14.0);

        // Leaving Match starts from the plate's current glass, then edits apply.
        previews.apply_patch(&patch(r#"{"match_plate":false}"#), &plate);
        assert_eq!(previews.popup_glass(&plate), &plate);
        previews.apply_patch(&patch(r#"{"glass":{"background_opacity":0.6}}"#), &plate);
        assert_eq!(previews.popup_glass(&plate).background_opacity, 0.6);
        plate.background_opacity = 0.2;
        assert_eq!(previews.popup_glass(&plate).background_opacity, 0.6);
        // A repeated "off" keeps the copy.
        previews.apply_patch(&patch(r#"{"match_plate":false}"#), &plate);
        assert_eq!(previews.popup_glass(&plate).background_opacity, 0.6);
        assert_eq!(previews.corner_radius, 14.0);

        // Back to Match drops the copy.
        previews.apply_patch(&patch(r#"{"match_plate":true}"#), &plate);
        assert_eq!(previews.glass, None);
        assert_eq!(previews.popup_glass(&plate), &plate);
        assert_eq!(previews.corner_radius, 14.0);
    }

    #[test]
    fn popup_appearance_resets_alone() {
        let baseline = WindowPreviewSettings::default();
        let mut previews = WindowPreviewSettings {
            thumbnail_width: 320.0,
            glass: Some(PlateShapeSettings::default()),
            corner_radius: 20.0,
            ..Default::default()
        };
        previews.reset(PreviewTarget::Appearance, &baseline);
        assert_eq!(previews.glass, None);
        assert_eq!(previews.corner_radius, 10.0);
        assert_eq!(previews.thumbnail_width, 320.0);
    }

    #[test]
    fn files_menu_patch_updates_only_named_provider_settings() {
        let mut config = Config::default();
        config.apply_files_menu_patch(&FilesMenuSettingsPatch {
            recent_enabled: Some(false),
            recent_limit: Some(200),
            media_controls: Some(false),
            ..Default::default()
        });
        assert!(!config.recent_files.enabled);
        assert_eq!(config.recent_files.limit, RECENT_FILES_LIMIT_MAX);
        assert!(!config.menus.media_controls);
        assert!(config.menus.places_and_devices);
        assert!(!config.menus.arrows);
        assert_eq!(config.layout, LayoutSettings::default());
    }

    #[test]
    fn menu_arrows_default_off_and_survive_settings_roundtrip() {
        let legacy: MenuSettings = serde_json::from_str(
            r#"{"media_controls":false,"places_and_devices":true}"#,
        )
        .unwrap();
        assert!(!legacy.arrows);
        let mut config = Config::default();
        config.menus = legacy;
        config.apply_files_menu_patch(&FilesMenuSettingsPatch {
            arrows: Some(true),
            ..Default::default()
        });
        assert!(config.menus.arrows);
        assert!(!config.menus.media_controls);
        let saved = serde_json::to_string(&config.dock_settings()).unwrap();
        let restored: DockSettings = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.menus, config.menus);
        config.apply_files_menu_patch(&FilesMenuSettingsPatch {
            arrows: Some(false),
            ..Default::default()
        });
        assert!(!config.menus.arrows);
    }

    #[test]
    fn recent_limit_and_empty_override_keys_are_normalized() {
        let mut recent = RecentFilesConfig {
            enabled: false,
            limit: 200,
            app_overrides: HashMap::from([
                ("".to_string(), true),
                ("org.example.App".to_string(), true),
            ]),
        };
        recent.normalize();
        assert_eq!(recent.limit, RECENT_FILES_LIMIT_MAX);
        assert_eq!(recent.app_overrides.len(), 1);
    }

    #[test]
    fn app_override_wins_and_missing_inherits() {
        let recent = RecentFilesConfig {
            enabled: false,
            limit: 10,
            app_overrides: HashMap::from([("org.example.App".to_string(), true)]),
        };
        assert!(recent.enabled_for("org.example.App"));
        assert!(!recent.enabled_for("org.other.App"));
    }

    #[test]
    fn surface_settings_are_normalized_as_one_contract() {
        let mut settings = SurfaceSettings {
            plate: PlateShapeSettings {
                radius: -4.0,
                blur_radius: f64::INFINITY,
                k: 5.0,
                background_color: "not-a-color".into(),
                background_opacity: 2.0,
                outline_style: "unknown".into(),
                outer_outline_color: "invalid".into(),
                inner_outline_color: "also-invalid".into(),
                glass_deep_depth: f64::NAN,
                glass_deep_light: -1.0,
                glass_rim_depth: 99.0,
                glass_rim_light: 2.0,
                glass_outer_width: 0.0,
                glass_outer_opacity: f64::INFINITY,
                glass_outer_plus_darker: false,
                glass_outer_center_strength: 2.0,
                glass_outer_corner_reach: f64::NAN,
            },
            tooltip: TooltipShapeSettings {
                radius: 5.0,
                glass_radius: 99.0,
                k: 5.0,
                background_color: "not-a-color".into(),
                background_opacity: -1.0,
                outline_style: "GLASS".into(),
                outer_outline_color: "invalid".into(),
                inner_outline_color: "also-invalid".into(),
                glass_deep_depth: f64::NAN,
                glass_deep_light: -1.0,
                glass_rim_depth: 99.0,
                glass_rim_light: 2.0,
                glass_outer_width: 0.0,
                glass_outer_opacity: f64::INFINITY,
                glass_outer_plus_darker: false,
                glass_outer_center_strength: 2.0,
                glass_outer_corner_reach: f64::NAN,
                arrow_height: 4.0,
                arrow_half: 2.0,
                shoulder: 10.0,
                tip_radius: 10.0,
                inset: -1.0,
                feather: 0.0,
                padding_x: 99.0,
                padding_y: -2.0,
            },
            icon_shadow: IconShadowSettings::default(),
            counter_badge: CounterBadgeSettings {
                size: 99.0,
                font_size: 99.0,
                background_color: "invalid".into(),
                text_color: "#abcdef".into(),
                outline_color: "also-invalid".into(),
                ..Default::default()
            },
        };
        settings.normalize();
        assert_eq!(settings.plate.radius, 1.0);
        assert_eq!(settings.plate.blur_radius, 32.0);
        assert_eq!(settings.plate.k, 0.95);
        assert_eq!(settings.plate.background_color, "#000000");
        assert_eq!(settings.plate.background_opacity, 1.0);
        assert_eq!(settings.plate.outline_style, "dual");
        assert_eq!(settings.plate.outer_outline_color, "#121212");
        assert_eq!(settings.plate.inner_outline_color, "#FFFFFF");
        assert_eq!(settings.plate.glass_deep_depth, 25.6);
        assert_eq!(settings.plate.glass_deep_light, 0.0);
        assert_eq!(settings.plate.glass_rim_depth, 12.0);
        assert_eq!(settings.plate.glass_rim_light, 1.0);
        assert_eq!(settings.plate.glass_outer_width, 0.25);
        assert_eq!(settings.plate.glass_outer_opacity, 0.5);
        assert!(!settings.plate.glass_outer_plus_darker);
        assert_eq!(settings.plate.glass_outer_center_strength, 1.0);
        assert_eq!(settings.plate.glass_outer_corner_reach, 0.30);
        assert_eq!(settings.plate.blur_mask_inset(), 0.0);
        assert_eq!(settings.tooltip.shoulder, 10.0);
        assert_eq!(settings.tooltip.tip_radius, 10.0);
        assert_eq!(settings.tooltip.inset, 0.0);
        assert_eq!(settings.tooltip.feather, 0.25);
        assert_eq!(settings.tooltip.k, 0.95);
        assert_eq!(settings.tooltip.glass_radius, 32.0);
        assert_eq!(settings.tooltip.background_color, "#050505");
        assert_eq!(settings.tooltip.background_opacity, 0.0);
        assert_eq!(settings.tooltip.outline_style, "glass");
        assert_eq!(settings.tooltip.outer_outline_color, "#121212");
        assert_eq!(settings.tooltip.inner_outline_color, "#FFFFFF");
        assert_eq!(settings.tooltip.glass_deep_depth, 12.0);
        assert_eq!(settings.tooltip.glass_deep_light, 0.0);
        assert_eq!(settings.tooltip.glass_rim_depth, 12.0);
        assert_eq!(settings.tooltip.glass_rim_light, 1.0);
        assert_eq!(settings.tooltip.glass_outer_width, 0.25);
        assert_eq!(settings.tooltip.glass_outer_opacity, 0.5);
        assert!(!settings.tooltip.glass_outer_plus_darker);
        assert_eq!(settings.tooltip.glass_outer_center_strength, 1.0);
        assert_eq!(settings.tooltip.glass_outer_corner_reach, 0.30);
        assert!(settings.tooltip.squircle_exponent() > 3.0);
        assert_eq!(settings.tooltip.effective_radius(), 32.0);
        assert_eq!(settings.tooltip.padding_x, 48.0);
        assert_eq!(settings.tooltip.padding_y, 0.0);
        assert_eq!(settings.counter_badge.size, 36.0);
        assert_eq!(settings.counter_badge.font_size, 18.0);
        assert_eq!(settings.counter_badge.background_color, "#000000");
        assert_eq!(settings.counter_badge.text_color, "#ABCDEF");
        assert_eq!(settings.counter_badge.outline_color, "#585858");
    }

    #[test]
    fn counter_badge_old_configs_keep_enabled_counts_and_appearance() {
        let config: Config = serde_json::from_str(
            r##"{"surfaces":{"counter_badge":{"size":28,"text_color":"#ABCDEF"}}}"##,
        )
        .unwrap();
        let badge = config.surfaces.counter_badge;
        assert!(badge.enabled);
        assert_eq!(badge.label, CounterBadgeLabel::Count);
        assert_eq!(badge.size, 28.0);
        assert_eq!(badge.asterisk_size, 12.0);
        assert_eq!(badge.text_color, "#ABCDEF");
        assert_eq!(
            serde_json::from_str::<CounterBadgeSettings>("{}").unwrap(),
            CounterBadgeSettings::default()
        );
        let unknown: CounterBadgeSettings =
            serde_json::from_str(r#"{"label":"custom-text"}"#).unwrap();
        assert_eq!(unknown.label, CounterBadgeLabel::Count);
    }

    #[test]
    fn counter_badge_visibility_and_labels_round_trip_in_config_and_presets() {
        for label in [
            CounterBadgeLabel::Count,
            CounterBadgeLabel::Asterisk,
            CounterBadgeLabel::None,
        ] {
            for enabled in [true, false] {
                let mut config = Config::default();
                config.surfaces.counter_badge.enabled = enabled;
                config.surfaces.counter_badge.label = label;
                config.surfaces.counter_badge.asterisk_size = 16.0;
                let value = serde_json::to_value(&config).unwrap();
                assert_eq!(value["surfaces"]["counter_badge"]["enabled"], enabled);
                assert_eq!(value["surfaces"]["counter_badge"]["label"], label.as_str());
                assert_eq!(value["surfaces"]["counter_badge"]["asterisk_size"], 16.0);
                let loaded: Config = serde_json::from_value(value).unwrap();
                assert_eq!(loaded.surfaces.counter_badge, config.surfaces.counter_badge);

                let saved = config.dock_settings();
                let json = serde_json::to_string(&saved).unwrap();
                let preset: DockSettings = serde_json::from_str(&json).unwrap();
                let mut restored = Config::default();
                preset.apply_to(&mut restored);
                assert_eq!(restored.surfaces.counter_badge, config.surfaces.counter_badge);
            }
        }
    }

    #[test]
    fn counter_badge_sparse_patches_preserve_hidden_label_and_appearance() {
        let mut settings = SurfaceSettings::default();
        settings.counter_badge.size = 28.0;
        settings.counter_badge.background_color = "#123ABC".into();
        for patch in [
            r#"{"counter_badge":{"label":"asterisk"}}"#,
            r#"{"counter_badge":{"enabled":false}}"#,
            r#"{"counter_badge":{"label":"none"}}"#,
        ] {
            settings.apply_patch(&serde_json::from_str(patch).unwrap());
        }
        assert!(!settings.counter_badge.enabled);
        assert_eq!(settings.counter_badge.label, CounterBadgeLabel::None);
        settings.apply_patch(
            &serde_json::from_str(r#"{"counter_badge":{"enabled":true}}"#).unwrap(),
        );
        assert!(settings.counter_badge.enabled);
        assert_eq!(settings.counter_badge.label, CounterBadgeLabel::None);
        assert_eq!(settings.counter_badge.size, 28.0);
        assert_eq!(settings.counter_badge.background_color, "#123ABC");
        assert_eq!(settings.plate, PlateShapeSettings::default());
    }

    #[test]
    fn counter_badge_asterisk_size_is_independent_and_fits_the_circle() {
        let mut settings = CounterBadgeSettings::default();
        let patch: CounterBadgePatch = serde_json::from_str(
            r#"{"label":"asterisk","asterisk_size":17.6}"#,
        )
        .unwrap();
        settings.apply_patch(&patch);
        assert_eq!(settings.asterisk_size, 18.0);
        assert_eq!(settings.font_size, 12.0);
        assert_eq!(settings.size, 22.0);

        settings.apply_patch(&CounterBadgePatch {
            font_size: Some(9.0),
            label: Some(CounterBadgeLabel::Count),
            ..Default::default()
        });
        assert_eq!(settings.asterisk_size, 18.0);
        settings.apply_patch(&CounterBadgePatch {
            label: Some(CounterBadgeLabel::Asterisk),
            asterisk_size: Some(8.0),
            ..Default::default()
        });
        assert_eq!(settings.font_size, 9.0);

        settings.apply_patch(&CounterBadgePatch {
            size: Some(36.0),
            asterisk_size: Some(99.0),
            ..Default::default()
        });
        assert_eq!(settings.asterisk_size, 32.0);
        settings.apply_patch(&CounterBadgePatch {
            size: Some(16.0),
            ..Default::default()
        });
        assert_eq!(settings.asterisk_size, 12.0);

        for (requested, expected) in [(0.0, 6.0), (f64::NAN, 12.0), (f64::INFINITY, 12.0)] {
            settings.apply_patch(&CounterBadgePatch {
                asterisk_size: Some(requested),
                ..Default::default()
            });
            assert_eq!(settings.asterisk_size, expected);
            assert_eq!(settings.size, 16.0);
            assert_eq!(settings.font_size, 9.0);
        }
    }

    #[test]
    fn counter_badge_type_is_capped_by_the_pill_it_sits_in() {
        // The Settings slider mirrors this ceiling (see AppearanceSection's
        // badgeTextMax); if the two ever diverge the text slider springs back.
        let mut settings = SurfaceSettings::default();
        settings.apply_patch(&SurfaceSettingsPatch {
            counter_badge: Some(CounterBadgePatch {
                size: Some(16.0),
                font_size: Some(18.0),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert_eq!(settings.counter_badge.size, 16.0);
        assert_eq!(settings.counter_badge.font_size, 12.0);

        // Shrinking the pill later pulls type down with it, and the floor holds.
        settings.apply_patch(&SurfaceSettingsPatch {
            counter_badge: Some(CounterBadgePatch {
                size: Some(0.0),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert_eq!(settings.counter_badge.size, 16.0);
        assert_eq!(settings.counter_badge.font_size, 12.0);
    }

    #[test]
    fn sparse_surface_patch_retains_other_fields_and_normalizes_dependencies() {
        let mut settings = SurfaceSettings::default();
        settings.apply_patch(&SurfaceSettingsPatch {
            plate: Some(PlateShapePatch {
                radius: Some(40.0),
                outline_style: Some("GLASS".into()),
                outer_outline_color: Some("#234567".into()),
                glass_rim_light: Some(0.4),
                glass_outer_plus_darker: Some(false),
                glass_outer_center_strength: Some(0.6),
                glass_outer_corner_reach: Some(0.25),
                ..Default::default()
            }),
            tooltip: Some(TooltipShapePatch {
                arrow_half: Some(2.0),
                shoulder: Some(9.0),
                glass_outer_plus_darker: Some(false),
                glass_outer_center_strength: Some(0.7),
                glass_outer_corner_reach: Some(0.2),
                ..Default::default()
            }),
            counter_badge: Some(CounterBadgePatch {
                size: Some(27.6),
                font_size: Some(15.0),
                background_color: Some("#123abc".into()),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert_eq!(settings.plate.radius, 40.0);
        assert_eq!(settings.plate.blur_radius, default_plate_blur_radius());
        assert_eq!(settings.plate.outline_style, "glass");
        assert_eq!(settings.plate.outer_outline_color, "#234567");
        assert_eq!(settings.plate.inner_outline_color, "#FFFFFF");
        assert_eq!(settings.plate.glass_rim_light, 0.4);
        assert!(!settings.plate.glass_outer_plus_darker);
        assert_eq!(settings.plate.glass_outer_center_strength, 0.6);
        assert_eq!(settings.plate.glass_outer_corner_reach, 0.25);
        assert_eq!(settings.plate.glass_deep_depth, default_glass_deep_depth());
        assert_eq!(settings.plate.blur_mask_inset(), 0.5);
        assert_eq!(settings.tooltip.arrow_half, 2.0);
        assert_eq!(settings.tooltip.shoulder, 9.0);
        assert!(!settings.tooltip.glass_outer_plus_darker);
        assert_eq!(settings.tooltip.glass_outer_center_strength, 0.7);
        assert_eq!(settings.tooltip.glass_outer_corner_reach, 0.2);
        assert_eq!(settings.tooltip.radius, default_tooltip_radius());
        assert_eq!(settings.counter_badge.size, 28.0);
        assert_eq!(settings.counter_badge.font_size, 15.0);
        assert_eq!(settings.counter_badge.background_color, "#123ABC");
        assert_eq!(
            settings.counter_badge.text_color,
            default_counter_badge_text_color()
        );
    }

    #[test]
    fn tooltip_and_plate_styles_are_independent() {
        let mut settings = SurfaceSettings::default();
        settings.apply_patch(&SurfaceSettingsPatch {
            plate: Some(PlateShapePatch {
                outline_style: Some("glass".into()),
                glass_rim_light: Some(0.7),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert_eq!(settings.plate.outline_style, "glass");
        assert_eq!(settings.tooltip.outline_style, "dual");

        settings.apply_patch(&SurfaceSettingsPatch {
            tooltip: Some(TooltipShapePatch {
                outline_style: Some("glass".into()),
                glass_rim_light: Some(0.19),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert_eq!(settings.plate.outline_style, "glass");
        assert_eq!(settings.plate.glass_rim_light, 0.7);
        assert_eq!(settings.tooltip.outline_style, "glass");
        assert_eq!(settings.tooltip.glass_rim_light, 0.19);

        settings.apply_patch(&SurfaceSettingsPatch {
            plate: Some(PlateShapePatch {
                outline_style: Some("dual".into()),
                ..Default::default()
            }),
            ..Default::default()
        });
        assert_eq!(settings.plate.outline_style, "dual");
        assert_eq!(settings.tooltip.outline_style, "glass");
    }

    #[test]
    fn sparse_layout_patch_rounds_pixels_and_normalizes_indicator_dependency() {
        let mut settings = LayoutSettings::default();
        assert!(settings.auto_fit_icons);
        settings.apply_patch(&LayoutSettingsPatch {
            icon_size: Some(61.6),
            auto_fit_icons: Some(false),
            bottom_padding: Some(9.0),
            indicator_size: Some(7.0),
            indicator_offset: Some(20.0),
            ..Default::default()
        });
        assert_eq!(settings.icon_size, 62.0);
        assert!(!settings.auto_fit_icons);
        assert_eq!(settings.bottom_padding, 9.0);
        assert_eq!(settings.indicator_size, 7.0);
        assert_eq!(settings.indicator_offset, 2.0);
        assert_eq!(settings.tile_gap, default_tile_gap());
        assert_eq!(settings.max_zoom, default_max_zoom());
        assert_eq!(settings.falloff_radius, default_falloff_radius());
    }

    #[test]
    fn falloff_radius_is_clamped_to_a_usable_span() {
        let mut settings = LayoutSettings::default();
        settings.apply_patch(&LayoutSettingsPatch {
            falloff_radius: Some(4.0), // narrower than a tile: only the hovered icon moves
            ..Default::default()
        });
        assert_eq!(settings.falloff_radius, 40.0);

        settings.apply_patch(&LayoutSettingsPatch {
            falloff_radius: Some(9000.0),
            ..Default::default()
        });
        assert_eq!(settings.falloff_radius, 400.0);

        settings.apply_patch(&LayoutSettingsPatch {
            falloff_radius: Some(f64::NAN),
            ..Default::default()
        });
        assert_eq!(settings.falloff_radius, default_falloff_radius());
    }

    #[test]
    fn behavior_patch_is_sparse_and_clamps_out_of_range_timings() {
        let mut settings = BehaviorSettings::default();
        settings.apply_patch(&BehaviorSettingsPatch {
            launch_animation: Some(LaunchAnimation::Elastic),
            hover_delay_ms: Some(900),
            ..Default::default()
        });
        assert_eq!(settings.launch_animation, LaunchAnimation::Elastic);
        assert_eq!(settings.hover_delay_ms, 500);
        assert_eq!(settings.thumbnail_dwell_ms, 350);
        assert_eq!(settings.visibility, DockVisibilitySettings::default());
        assert!(!settings.current_desktop_only);
        settings.apply_patch(&BehaviorSettingsPatch {
            current_desktop_only: Some(true),
            ..Default::default()
        });
        assert!(settings.current_desktop_only);
    }

    #[test]
    fn visibility_patch_is_sparse_and_normalized() {
        let mut settings = DockVisibilitySettings::default();
        settings.apply_patch(&DockVisibilitySettingsPatch {
            mode: Some(VisibilityMode::DodgeWindows),
            edge_span_px: Some(2),
            edge_span_dynamic: Some(true),
            edge_sensitivity_px: Some(500),
            reveal_delay_ms: Some(9_000),
            hide_delay_ms: Some(8_000),
            dodge_gap_px: Some(100),
            animation_ms: Some(4_000),
            settings_reveal: Some(false),
        });
        assert_eq!(settings.mode, VisibilityMode::DodgeWindows);
        assert_eq!(settings.edge_span_px, 64);
        assert!(settings.edge_span_dynamic);
        assert_eq!(settings.edge_sensitivity_px, 64);
        assert_eq!(settings.reveal_delay_ms, 2_000);
        assert_eq!(settings.hide_delay_ms, 5_000);
        assert_eq!(settings.dodge_gap_px, 64);
        assert_eq!(settings.animation_ms, 1_000);
        assert!(!settings.settings_reveal);

        assert!(!settings.reserves_space());
        assert!(settings.can_hide());

        settings.mode = VisibilityMode::AlwaysVisible;
        assert!(settings.reserves_space());
        assert!(!settings.can_hide());
    }

    #[test]
    fn unknown_mode_keys_degrade_to_defaults_without_failing_the_load() {
        // Hand-edited or stale config values used to be repaired by
        // load-time normalization; the lenient enum Deserialize owns it now,
        // so no caller can observe an invalid mode in the first place.
        let config: Config = serde_json::from_str(
            r#"{"dock_mode":"sideways","behavior":{"visibility":{"mode":"nope"}}}"#,
        )
        .unwrap();
        assert_eq!(config.dock_mode, DockMode::Floating);
        assert_eq!(config.behavior.visibility.mode, VisibilityMode::AlwaysVisible);

        let behavior: BehaviorSettings =
            serde_json::from_str(r#"{"launch_animation":"z"}"#).unwrap();
        assert_eq!(behavior.launch_animation, LaunchAnimation::Bounce);
        let mac_behavior: BehaviorSettings =
            serde_json::from_str(r#"{"launch_animation":"m"}"#).unwrap();
        assert_eq!(mac_behavior.launch_animation, LaunchAnimation::MacOs);

        assert_eq!(DockMode::from_key("unknown"), None);
        assert_eq!(VisibilityMode::from_key("unknown"), None);
        assert_eq!(LaunchAnimation::from_key("unknown"), None);
        assert_eq!(LaunchAnimation::from_key("m"), Some(LaunchAnimation::MacOs));
    }

    #[test]
    fn modes_persist_as_their_stable_string_keys() {
        let mut config = Config {
            dock_mode: DockMode::Docked,
            ..Default::default()
        };
        config.behavior.visibility.mode = VisibilityMode::AutoHide;
        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains(r#""dock_mode":"docked""#));
        assert!(json.contains(r#""mode":"auto_hide""#));
        assert!(json.contains(r#""launch_animation":"a""#));

        let round_tripped: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(round_tripped.dock_mode, DockMode::Docked);
        assert_eq!(round_tripped.behavior.visibility.mode, VisibilityMode::AutoHide);
    }

    #[test]
    fn presets_capture_full_dock_state_and_become_the_baseline() {
        let mut config = Config::default();
        config.layout.icon_size = 72.0;
        config.surfaces.icon_shadow.enabled = false;
        config
            .recent_files
            .app_overrides
            .insert("org.example.App".into(), false);

        let saved = config.dock_settings();
        config.layout.icon_size = 42.0;
        assert_ne!(config.dock_settings(), saved);
        // A preset is a whole DockSettings applied back over the config; the
        // storage of them lives in crate::presets, which owns those tests.
        saved.apply_to(&mut config);
        assert_eq!(config.dock_settings(), saved);
    }

    #[test]
    fn inline_presets_are_normalized_for_migration_and_the_baseline_name_is_kept() {
        let mut config = Config::default();
        config.legacy_presets = vec![
            SettingsPreset {
                name: "  Night  ".into(),
                settings: DockSettings::default(),
            },
            SettingsPreset {
                name: "night".into(),
                settings: DockSettings::default(),
            },
            SettingsPreset {
                name: "\n".into(),
                settings: DockSettings::default(),
            },
        ];
        config.active_preset = Some("Nowhere".into());
        config.normalize();

        assert_eq!(config.legacy_presets.len(), 1, "trimmed, deduped case-insensitively");
        assert_eq!(config.legacy_presets[0].name, "Night");
        // Not pruned against the store: resolving it would mean a directory
        // scan on every load, and a dangling name already reads as defaults.
        assert_eq!(config.active_preset.as_deref(), Some("Nowhere"));
    }

}
