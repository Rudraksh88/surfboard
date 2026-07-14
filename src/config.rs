//! Persisted dock settings. This remains deliberately small until the full
//! settings UI lands, but normalization belongs here so every caller sees a
//! valid runtime value even when config.json was edited by hand.

use std::collections::HashMap;

pub const RECENT_FILES_LIMIT_MAX: u8 = 10;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Config {
    #[serde(default = "default_dock_mode")]
    pub dock_mode: String,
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
    /// Last normal (non-maximized) Settings toplevel allocation.
    #[serde(default)]
    pub settings_window: SettingsWindowSettings,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct SurfaceSettings {
    #[serde(default)]
    pub plate: PlateShapeSettings,
    #[serde(default)]
    pub tooltip: TooltipShapeSettings,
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
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct TooltipShapeSettings {
    #[serde(default = "default_tooltip_radius")]
    pub radius: f64,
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
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct LayoutSettings {
    #[serde(default = "default_icon_size")]
    pub icon_size: f64,
    #[serde(default = "default_max_zoom")]
    pub max_zoom: f64,
    #[serde(default = "default_tile_gap")]
    pub tile_gap: f64,
    #[serde(default = "default_side_padding")]
    pub side_padding: f64,
    #[serde(default = "default_top_padding")]
    pub top_padding: f64,
    #[serde(default = "default_bottom_padding")]
    pub bottom_padding: f64,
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
    pub max_zoom: Option<f64>,
    #[serde(default)]
    pub tile_gap: Option<f64>,
    #[serde(default)]
    pub side_padding: Option<f64>,
    #[serde(default)]
    pub top_padding: Option<f64>,
    #[serde(default)]
    pub bottom_padding: Option<f64>,
    #[serde(default)]
    pub indicator_offset: Option<f64>,
    #[serde(default)]
    pub floating_margin: Option<f64>,
    #[serde(default)]
    pub reserved_top_clearance: Option<f64>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct BehaviorSettings {
    #[serde(default = "default_launch_animation")]
    pub launch_animation: String,
    #[serde(default = "default_hover_delay_ms")]
    pub hover_delay_ms: u32,
    #[serde(default = "default_thumbnail_dwell_ms")]
    pub thumbnail_dwell_ms: u32,
    #[serde(default = "default_thumbnail_grace_ms")]
    pub thumbnail_grace_ms: u32,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BehaviorSettingsPatch {
    #[serde(default)]
    pub launch_animation: Option<String>,
    #[serde(default)]
    pub hover_delay_ms: Option<u32>,
    #[serde(default)]
    pub thumbnail_dwell_ms: Option<u32>,
    #[serde(default)]
    pub thumbnail_grace_ms: Option<u32>,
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
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct MenuSettings {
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
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TooltipShapePatch {
    #[serde(default)]
    pub radius: Option<f64>,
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
}

impl SurfaceSettings {
    pub fn normalize(&mut self) {
        self.plate.normalize();
        self.tooltip.normalize();
    }

    pub fn apply_patch(&mut self, patch: &SurfaceSettingsPatch) {
        if let Some(plate) = &patch.plate {
            if let Some(value) = plate.radius {
                self.plate.radius = value;
            }
            if let Some(value) = plate.blur_radius {
                self.plate.blur_radius = value;
            }
            if let Some(value) = plate.k {
                self.plate.k = value;
            }
        }
        if let Some(tooltip) = &patch.tooltip {
            if let Some(value) = tooltip.radius {
                self.tooltip.radius = value;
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
        }
        self.normalize();
    }
}

impl PlateShapeSettings {
    pub fn normalize(&mut self) {
        self.radius = finite_or(self.radius, default_plate_radius()).clamp(1.0, 64.0);
        self.blur_radius =
            finite_or(self.blur_radius, default_plate_blur_radius()).clamp(1.0, 64.0);
        self.k = finite_or(self.k, default_plate_k()).clamp(0.552_284_749_8, 0.95);
    }

    /// Superellipse exponent whose midpoint matches the configured cubic.
    pub fn squircle_exponent(&self) -> f64 {
        let midpoint = 0.5 + 0.375 * self.k;
        -std::f64::consts::LN_2 / midpoint.ln()
    }
}

impl TooltipShapeSettings {
    pub fn normalize(&mut self) {
        self.radius = finite_or(self.radius, default_tooltip_radius()).clamp(0.5, 32.0);
        self.arrow_height =
            finite_or(self.arrow_height, default_tooltip_arrow_height()).clamp(1.0, 32.0);
        self.arrow_half = finite_or(self.arrow_half, default_tooltip_arrow_half()).clamp(0.5, 32.0);
        self.shoulder =
            finite_or(self.shoulder, default_tooltip_shoulder()).clamp(0.0, self.arrow_half * 0.8);
        self.tip_radius = finite_or(self.tip_radius, default_tooltip_tip_radius())
            .clamp(0.0, (self.arrow_height * 0.3).min(self.arrow_half * 0.3));
        self.inset = finite_or(self.inset, default_tooltip_inset()).clamp(0.0, 8.0);
        self.feather = finite_or(self.feather, default_tooltip_feather()).clamp(0.25, 4.0);
    }
}

impl LayoutSettings {
    pub fn normalize(&mut self) {
        self.icon_size = pixel_metric(self.icon_size, default_icon_size(), 24.0, 96.0);
        self.max_zoom = finite_or(self.max_zoom, default_max_zoom()).clamp(1.0, 2.5);
        self.tile_gap = pixel_metric(self.tile_gap, default_tile_gap(), 0.0, 48.0);
        self.side_padding = pixel_metric(self.side_padding, default_side_padding(), 0.0, 64.0);
        self.top_padding = pixel_metric(self.top_padding, default_top_padding(), 0.0, 64.0);
        self.bottom_padding =
            pixel_metric(self.bottom_padding, default_bottom_padding(), 4.0, 64.0);
        self.indicator_offset = pixel_metric(
            self.indicator_offset,
            default_indicator_offset(),
            0.0,
            (self.bottom_padding - 4.0).max(0.0),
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
        if let Some(value) = patch.max_zoom {
            self.max_zoom = value;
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
        if self.launch_animation != "a" && self.launch_animation != "c" {
            self.launch_animation = default_launch_animation();
        }
        self.hover_delay_ms = self.hover_delay_ms.min(500);
        self.thumbnail_dwell_ms = self.thumbnail_dwell_ms.min(1_500);
        self.thumbnail_grace_ms = self.thumbnail_grace_ms.min(1_000);
    }

    pub fn apply_patch(&mut self, patch: &BehaviorSettingsPatch) {
        if let Some(value) = &patch.launch_animation {
            self.launch_animation = value.clone();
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
        self.normalize();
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
        self.panel_padding = pixel_metric(
            self.panel_padding,
            default_thumbnail_padding(),
            4.0,
            32.0,
        );
    }

    pub fn apply_patch(&mut self, patch: &WindowPreviewSettingsPatch) {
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
        self.normalize();
    }
}

impl MenuSettings {
    pub fn apply_patch(&mut self, patch: &FilesMenuSettingsPatch) {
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
        }
    }
}

impl Default for PlateShapeSettings {
    fn default() -> Self {
        Self {
            radius: default_plate_radius(),
            blur_radius: default_plate_blur_radius(),
            k: default_plate_k(),
        }
    }
}

impl Default for TooltipShapeSettings {
    fn default() -> Self {
        Self {
            radius: default_tooltip_radius(),
            arrow_height: default_tooltip_arrow_height(),
            arrow_half: default_tooltip_arrow_half(),
            shoulder: default_tooltip_shoulder(),
            tip_radius: default_tooltip_tip_radius(),
            inset: default_tooltip_inset(),
            feather: default_tooltip_feather(),
        }
    }
}

impl Default for LayoutSettings {
    fn default() -> Self {
        Self {
            icon_size: default_icon_size(),
            max_zoom: default_max_zoom(),
            tile_gap: default_tile_gap(),
            side_padding: default_side_padding(),
            top_padding: default_top_padding(),
            bottom_padding: default_bottom_padding(),
            indicator_offset: default_indicator_offset(),
            floating_margin: default_floating_margin(),
            reserved_top_clearance: default_reserved_top_clearance(),
        }
    }
}

impl Default for BehaviorSettings {
    fn default() -> Self {
        Self {
            launch_animation: default_launch_animation(),
            hover_delay_ms: default_hover_delay_ms(),
            thumbnail_dwell_ms: default_thumbnail_dwell_ms(),
            thumbnail_grace_ms: default_thumbnail_grace_ms(),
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
        }
    }
}

impl Default for MenuSettings {
    fn default() -> Self {
        Self {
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

#[derive(Clone, serde::Serialize, serde::Deserialize)]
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

impl Default for Config {
    fn default() -> Self {
        Self {
            dock_mode: default_dock_mode(),
            recent_files: RecentFilesConfig::default(),
            thumb_single_window: false,
            surfaces: SurfaceSettings::default(),
            layout: LayoutSettings::default(),
            behavior: BehaviorSettings::default(),
            window_previews: WindowPreviewSettings::default(),
            menus: MenuSettings::default(),
            settings_window: SettingsWindowSettings::default(),
        }
    }
}

fn finite_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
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
fn default_indicator_offset() -> f64 {
    6.0
}
fn default_floating_margin() -> f64 {
    8.0
}
fn default_reserved_top_clearance() -> f64 {
    0.0
}

fn default_launch_animation() -> String {
    "a".to_string()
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
fn default_tooltip_radius() -> f64 {
    5.0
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

fn default_true() -> bool {
    true
}

fn default_recent_files_limit() -> u8 {
    RECENT_FILES_LIMIT_MAX
}

fn default_dock_mode() -> String {
    "floating".to_string()
}

pub fn normalized_dock_mode(mode: &str) -> String {
    match mode {
        "floating" | "docked" => mode.to_string(),
        _ => default_dock_mode(),
    }
}

fn path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let cfg = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    std::path::PathBuf::from(cfg)
        .join("svelte-dock")
        .join("config.json")
}

pub fn load() -> Config {
    let mut config: Config = std::fs::read_to_string(path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    config.recent_files.normalize();
    config.surfaces.normalize();
    config.layout.normalize();
    config.behavior.normalize();
    config.window_previews.normalize();
    config.settings_window.normalize();
    config.dock_mode = normalized_dock_mode(&config.dock_mode);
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
        };
        previews.normalize();
        assert_eq!(previews.thumbnail_width, 280.0);
        assert_eq!(previews.thumbnail_height, 280.0);
        assert_eq!(previews.tile_gap, 0.0);
        assert_eq!(previews.panel_padding, 18.0);

        previews.apply_patch(&WindowPreviewSettingsPatch {
            thumbnail_width: Some(333.4),
            tile_gap: Some(21.6),
            ..Default::default()
        });
        assert_eq!(previews.thumbnail_width, 333.0);
        assert_eq!(previews.tile_gap, 22.0);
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
        assert_eq!(config.layout, LayoutSettings::default());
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
            },
            tooltip: TooltipShapeSettings {
                radius: 5.0,
                arrow_height: 4.0,
                arrow_half: 2.0,
                shoulder: 10.0,
                tip_radius: 10.0,
                inset: -1.0,
                feather: 0.0,
            },
        };
        settings.normalize();
        assert_eq!(settings.plate.radius, 1.0);
        assert_eq!(settings.plate.blur_radius, 32.0);
        assert_eq!(settings.plate.k, 0.95);
        assert_eq!(settings.tooltip.shoulder, 1.6);
        assert_eq!(settings.tooltip.tip_radius, 0.6);
        assert_eq!(settings.tooltip.inset, 0.0);
        assert_eq!(settings.tooltip.feather, 0.25);
    }

    #[test]
    fn sparse_surface_patch_retains_other_fields_and_normalizes_dependencies() {
        let mut settings = SurfaceSettings::default();
        settings.apply_patch(&SurfaceSettingsPatch {
            plate: Some(PlateShapePatch {
                radius: Some(40.0),
                ..Default::default()
            }),
            tooltip: Some(TooltipShapePatch {
                arrow_half: Some(2.0),
                shoulder: Some(9.0),
                ..Default::default()
            }),
        });
        assert_eq!(settings.plate.radius, 40.0);
        assert_eq!(settings.plate.blur_radius, default_plate_blur_radius());
        assert_eq!(settings.tooltip.arrow_half, 2.0);
        assert_eq!(settings.tooltip.shoulder, 1.6);
        assert_eq!(settings.tooltip.radius, default_tooltip_radius());
    }

    #[test]
    fn sparse_layout_patch_rounds_pixels_and_normalizes_indicator_dependency() {
        let mut settings = LayoutSettings::default();
        settings.apply_patch(&LayoutSettingsPatch {
            icon_size: Some(61.6),
            bottom_padding: Some(9.0),
            indicator_offset: Some(20.0),
            ..Default::default()
        });
        assert_eq!(settings.icon_size, 62.0);
        assert_eq!(settings.bottom_padding, 9.0);
        assert_eq!(settings.indicator_offset, 5.0);
        assert_eq!(settings.tile_gap, default_tile_gap());
        assert_eq!(settings.max_zoom, default_max_zoom());
    }

    #[test]
    fn behavior_patch_is_sparse_and_rejects_invalid_animation_names() {
        let mut settings = BehaviorSettings::default();
        settings.apply_patch(&BehaviorSettingsPatch {
            launch_animation: Some("unknown".into()),
            hover_delay_ms: Some(900),
            ..Default::default()
        });
        assert_eq!(settings.launch_animation, "a");
        assert_eq!(settings.hover_delay_ms, 500);
        assert_eq!(settings.thumbnail_dwell_ms, 350);
        assert_eq!(normalized_dock_mode("unknown"), "floating");
    }
}
