//! Folder stacks settings (Settings → Stacks): the Grid's glass and selection
//! colour, thumbnails, video previews, the Fan's curve, defaults for new folder
//! pins and the preview cache. Choices and ranges: docs/stacks-settings.md.
use super::{default_true, finite_or, normalize_hex_color, PlateShapePatch, PlateShapeSettings};
use crate::stack_settings::{Sort, View};

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, Default, PartialEq)]
pub struct StackSettings {
    #[serde(default)]
    pub grid: GridSettings,
    #[serde(default)]
    pub thumbnails: ThumbnailSettings,
    #[serde(default)]
    pub video: VideoSettings,
    #[serde(default)]
    pub fan: FanSettings,
    #[serde(default)]
    pub new_pins: PinDefaults,
    #[serde(default)]
    pub cache: CacheSettings,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct GridSettings {
    /// The panel's own glass; None wears the dock plate's ("Match dock plate").
    #[serde(default)]
    pub glass: Option<PlateShapeSettings>,
    #[serde(default)]
    pub selection: SelectionAccent,
    /// Used by `SelectionAccent::Custom`; seeded with the mockup's blue.
    #[serde(default = "default_selection_color")]
    pub selection_color: String,
    #[serde(default = "default_selection_opacity")]
    pub selection_opacity: f64,
}

/// Fill behind selected Grid labels and the search field's text selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionAccent {
    /// White at 0.2 (user, 2026-09-27).
    #[default]
    White,
    /// The desktop's accent colour, opaque, as Dolphin selects.
    System,
    Custom,
}

impl SelectionAccent {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::System => "system",
            Self::Custom => "custom",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "white" => Some(Self::White),
            "system" => Some(Self::System),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

key_string_enum_serde!(SelectionAccent);

/// Photo frames and the drop shadow shared by Fan and Grid. Video filmstrips
/// keep their own rails; the shadow applies to both.
#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct ThumbnailSettings {
    #[serde(default = "default_frame_width")]
    pub frame_width: f64,
    #[serde(default = "default_frame_color")]
    pub frame_color: String,
    #[serde(default = "default_frame_opacity")]
    pub frame_opacity: f64,
    #[serde(default)]
    pub corner_radius: f64,
    /// Off drops the shadow's effect layer, not just its opacity.
    #[serde(default = "default_true")]
    pub shadow: bool,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct VideoSettings {
    /// Off: video MIME icons only, no extraction and no cached previews.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Sources above this many megabytes (10^6 bytes) keep their icon, cached
    /// previews included; None has no limit.
    #[serde(default = "default_video_max_source_mb")]
    pub max_source_mb: Option<u32>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct FanSettings {
    /// How far the top row sits right of the bottom one (FanLayout.js `bend`).
    #[serde(default = "default_fan_bend")]
    pub bend: f64,
}

/// What a new folder pin opens as, and what its "Default" item count means.
#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct PinDefaults {
    #[serde(default, deserialize_with = "lenient_view")]
    pub view: View,
    #[serde(default = "default_fan_limit")]
    pub fan_limit: u8,
    #[serde(default = "default_grid_limit")]
    pub grid_limit: u8,
    #[serde(default, deserialize_with = "lenient_sort")]
    pub sort: Sort,
}

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
pub struct CacheSettings {
    /// Preview cache budget across folders, in MiB.
    #[serde(default = "default_preview_mib")]
    pub preview_mib: u32,
}

impl Default for GridSettings {
    fn default() -> Self {
        Self {
            glass: None,
            selection: SelectionAccent::default(),
            selection_color: default_selection_color(),
            selection_opacity: default_selection_opacity(),
        }
    }
}

impl Default for ThumbnailSettings {
    fn default() -> Self {
        Self {
            frame_width: default_frame_width(),
            frame_color: default_frame_color(),
            frame_opacity: default_frame_opacity(),
            corner_radius: 0.0,
            shadow: true,
        }
    }
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            max_source_mb: default_video_max_source_mb(),
        }
    }
}

impl Default for FanSettings {
    fn default() -> Self {
        Self {
            bend: default_fan_bend(),
        }
    }
}

impl Default for PinDefaults {
    fn default() -> Self {
        Self {
            view: View::default(),
            fan_limit: default_fan_limit(),
            grid_limit: default_grid_limit(),
            sort: Sort::default(),
        }
    }
}

impl Default for CacheSettings {
    fn default() -> Self {
        Self {
            preview_mib: default_preview_mib(),
        }
    }
}

pub const PIN_LIMIT_MAX: u8 = 50;
pub const VIDEO_MAX_SOURCE_MB_MAX: u32 = 100_000;
pub const PREVIEW_MIB_MIN: u32 = 16;
pub const PREVIEW_MIB_MAX: u32 = 4096;

fn default_selection_color() -> String {
    "#067CE2".into()
}
fn default_selection_opacity() -> f64 {
    1.0
}
fn default_frame_width() -> f64 {
    2.0
}
fn default_frame_color() -> String {
    "#FFFFFF".into()
}
fn default_frame_opacity() -> f64 {
    0.7
}
fn default_video_max_source_mb() -> Option<u32> {
    Some(500)
}
fn default_fan_bend() -> f64 {
    75.0
}
fn default_fan_limit() -> u8 {
    8
}
fn default_grid_limit() -> u8 {
    PIN_LIMIT_MAX
}
fn default_preview_mib() -> u32 {
    64
}

/// A view added by a newer build (or a typo) must not reject the config.
fn lenient_view<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<View, D::Error> {
    let value = <serde_json::Value as serde::Deserialize>::deserialize(deserializer)?;
    Ok(if value == "grid" {
        View::Grid
    } else {
        View::Fan
    })
}

fn lenient_sort<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Sort, D::Error> {
    let value = <serde_json::Value as serde::Deserialize>::deserialize(deserializer)?;
    Ok(Sort::lenient(&value))
}

/// Present-but-null is `Some(None)`: "no limit" rather than "unchanged".
fn nullable<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    <Option<T> as serde::Deserialize>::deserialize(deserializer).map(Some)
}

impl StackSettings {
    pub fn normalize(&mut self) {
        let grid = &mut self.grid;
        if let Some(glass) = &mut grid.glass {
            glass.normalize();
        }
        grid.selection_color =
            normalize_hex_color(&grid.selection_color, &default_selection_color());
        grid.selection_opacity =
            finite_or(grid.selection_opacity, default_selection_opacity()).clamp(0.0, 1.0);

        let thumbnails = &mut self.thumbnails;
        thumbnails.frame_width =
            half_pixels(finite_or(thumbnails.frame_width, default_frame_width())).clamp(0.0, 6.0);
        thumbnails.frame_color =
            normalize_hex_color(&thumbnails.frame_color, &default_frame_color());
        thumbnails.frame_opacity =
            finite_or(thumbnails.frame_opacity, default_frame_opacity()).clamp(0.0, 1.0);
        thumbnails.corner_radius =
            half_pixels(finite_or(thumbnails.corner_radius, 0.0)).clamp(0.0, 16.0);

        self.video.max_source_mb = self
            .video
            .max_source_mb
            .map(|mb| mb.clamp(1, VIDEO_MAX_SOURCE_MB_MAX));

        self.fan.bend = finite_or(self.fan.bend, default_fan_bend())
            .round()
            .clamp(0.0, 150.0);

        let pins = &mut self.new_pins;
        pins.fan_limit = pins.fan_limit.clamp(1, PIN_LIMIT_MAX);
        pins.grid_limit = pins.grid_limit.clamp(1, PIN_LIMIT_MAX);

        self.cache.preview_mib = self
            .cache
            .preview_mib
            .clamp(PREVIEW_MIB_MIN, PREVIEW_MIB_MAX);
    }

    /// The glass the Grid panel wears: its own, or the dock plate's.
    pub fn grid_glass<'a>(&'a self, plate: &'a PlateShapeSettings) -> &'a PlateShapeSettings {
        self.grid.glass.as_ref().unwrap_or(plate)
    }

    /// Sparse update. Leaving "Match dock plate" starts the Grid's own glass
    /// from the plate's current values, so nothing changes until it is edited;
    /// returning to it drops the copy. Glass fields apply only to an own copy.
    pub fn apply_patch(&mut self, patch: &StackSettingsPatch, plate: &PlateShapeSettings) {
        if let Some(grid) = &patch.grid {
            match grid.match_plate {
                Some(true) => self.grid.glass = None,
                Some(false) if self.grid.glass.is_none() => self.grid.glass = Some(plate.clone()),
                _ => {}
            }
            if let (Some(glass), Some(changes)) = (&mut self.grid.glass, &grid.glass) {
                glass.apply_patch(changes);
            }
            if let Some(value) = grid.selection {
                self.grid.selection = value;
            }
            if let Some(value) = &grid.selection_color {
                self.grid.selection_color = value.clone();
            }
            if let Some(value) = grid.selection_opacity {
                self.grid.selection_opacity = value;
            }
        }
        if let Some(thumbnails) = &patch.thumbnails {
            if let Some(value) = thumbnails.frame_width {
                self.thumbnails.frame_width = value;
            }
            if let Some(value) = &thumbnails.frame_color {
                self.thumbnails.frame_color = value.clone();
            }
            if let Some(value) = thumbnails.frame_opacity {
                self.thumbnails.frame_opacity = value;
            }
            if let Some(value) = thumbnails.corner_radius {
                self.thumbnails.corner_radius = value;
            }
            if let Some(value) = thumbnails.shadow {
                self.thumbnails.shadow = value;
            }
        }
        if let Some(video) = &patch.video {
            if let Some(value) = video.enabled {
                self.video.enabled = value;
            }
            if let Some(value) = video.max_source_mb {
                self.video.max_source_mb = value;
            }
        }
        if let Some(value) = patch.fan.as_ref().and_then(|fan| fan.bend) {
            self.fan.bend = value;
        }
        if let Some(pins) = &patch.new_pins {
            if let Some(value) = pins.view {
                self.new_pins.view = value;
            }
            if let Some(value) = pins.fan_limit {
                self.new_pins.fan_limit = value;
            }
            if let Some(value) = pins.grid_limit {
                self.new_pins.grid_limit = value;
            }
            if let Some(value) = pins.sort {
                self.new_pins.sort = value;
            }
        }
        if let Some(value) = patch.cache.as_ref().and_then(|cache| cache.preview_mib) {
            self.cache.preview_mib = value;
        }
        self.normalize();
    }
}

/// Frames and radii sit on half pixels: whole device pixels at the 1.5 and
/// 2x scales the stacks snap to.
fn half_pixels(value: f64) -> f64 {
    (value * 2.0).round() / 2.0
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StackSettingsPatch {
    #[serde(default)]
    pub grid: Option<GridPatch>,
    #[serde(default)]
    pub thumbnails: Option<ThumbnailPatch>,
    #[serde(default)]
    pub video: Option<VideoPatch>,
    #[serde(default)]
    pub fan: Option<FanPatch>,
    #[serde(default)]
    pub new_pins: Option<PinDefaultsPatch>,
    #[serde(default)]
    pub cache: Option<CachePatch>,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GridPatch {
    #[serde(default)]
    pub match_plate: Option<bool>,
    #[serde(default)]
    pub glass: Option<PlateShapePatch>,
    #[serde(default)]
    pub selection: Option<SelectionAccent>,
    #[serde(default)]
    pub selection_color: Option<String>,
    #[serde(default)]
    pub selection_opacity: Option<f64>,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ThumbnailPatch {
    #[serde(default)]
    pub frame_width: Option<f64>,
    #[serde(default)]
    pub frame_color: Option<String>,
    #[serde(default)]
    pub frame_opacity: Option<f64>,
    #[serde(default)]
    pub corner_radius: Option<f64>,
    #[serde(default)]
    pub shadow: Option<bool>,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct VideoPatch {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default, deserialize_with = "nullable")]
    pub max_source_mb: Option<Option<u32>>,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FanPatch {
    #[serde(default)]
    pub bend: Option<f64>,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PinDefaultsPatch {
    #[serde(default)]
    pub view: Option<View>,
    #[serde(default)]
    pub fan_limit: Option<u8>,
    #[serde(default)]
    pub grid_limit: Option<u8>,
    #[serde(default)]
    pub sort: Option<Sort>,
}

#[derive(Clone, serde::Deserialize, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CachePatch {
    #[serde(default)]
    pub preview_mib: Option<u32>,
}

/// Which group a Settings restore returns to its baseline.
#[derive(Clone, Copy, Debug, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StackTarget {
    Grid,
    Thumbnails,
    Video,
    Fan,
    NewPins,
    Cache,
    All,
}

impl StackSettings {
    pub fn reset(&mut self, target: StackTarget, baseline: &StackSettings) {
        match target {
            StackTarget::Grid => self.grid = baseline.grid.clone(),
            StackTarget::Thumbnails => self.thumbnails = baseline.thumbnails.clone(),
            StackTarget::Video => self.video = baseline.video.clone(),
            StackTarget::Fan => self.fan = baseline.fan.clone(),
            StackTarget::NewPins => self.new_pins = baseline.new_pins.clone(),
            StackTarget::Cache => self.cache = baseline.cache.clone(),
            StackTarget::All => *self = baseline.clone(),
        }
        self.normalize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(json: &str) -> StackSettingsPatch {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn missing_group_and_fields_take_todays_values() {
        let settings: StackSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings, StackSettings::default());
        assert_eq!(settings.grid.glass, None);
        assert_eq!(settings.grid.selection, SelectionAccent::White);
        assert_eq!(settings.thumbnails.frame_width, 2.0);
        assert_eq!(settings.thumbnails.frame_opacity, 0.7);
        assert!(settings.thumbnails.shadow && settings.video.enabled);
        assert_eq!(settings.video.max_source_mb, Some(500));
        assert_eq!(settings.fan.bend, 75.0);
        assert_eq!(settings.new_pins.view, View::Fan);
        assert_eq!(
            (settings.new_pins.fan_limit, settings.new_pins.grid_limit),
            (8, 50)
        );
        assert_eq!(settings.new_pins.sort, Sort::Modified);
        let config: super::super::Config = serde_json::from_str("{}").unwrap();
        assert_eq!(config.stacks, StackSettings::default());
    }

    #[test]
    fn unknown_or_hand_edited_values_degrade_instead_of_rejecting() {
        let mut settings: StackSettings = serde_json::from_str(
            r##"{"grid":{"selection":"neon","selection_color":"blue","selection_opacity":3},
                "thumbnails":{"frame_width":2.3,"corner_radius":-4,"frame_color":"#abc"},
                "video":{"max_source_mb":0},"fan":{"bend":400.4},
                "new_pins":{"view":"list","fan_limit":0,"grid_limit":200,"sort":"size"},
                "cache":{"preview_mib":1}}"##,
        )
        .unwrap();
        settings.normalize();
        assert_eq!(settings.grid.selection, SelectionAccent::White);
        assert_eq!(settings.grid.selection_color, "#067CE2");
        assert_eq!(settings.grid.selection_opacity, 1.0);
        assert_eq!(settings.thumbnails.frame_width, 2.5);
        assert_eq!(settings.thumbnails.corner_radius, 0.0);
        assert_eq!(settings.thumbnails.frame_color, "#FFFFFF");
        assert_eq!(settings.video.max_source_mb, Some(1));
        assert_eq!(settings.fan.bend, 150.0);
        assert_eq!(settings.new_pins.view, View::Fan);
        assert_eq!(
            (settings.new_pins.fan_limit, settings.new_pins.grid_limit),
            (1, 50)
        );
        assert_eq!(settings.new_pins.sort, Sort::Modified);
        assert_eq!(settings.cache.preview_mib, PREVIEW_MIB_MIN);
    }

    #[test]
    fn leaving_match_plate_copies_the_plate_and_returning_drops_the_copy() {
        let mut plate = PlateShapeSettings::default();
        plate.background_opacity = 0.42;
        let mut settings = StackSettings::default();
        assert_eq!(settings.grid_glass(&plate), &plate);

        // Glass edits while matching change nothing.
        settings.apply_patch(&patch(r#"{"grid":{"glass":{"radius":40}}}"#), &plate);
        assert_eq!(settings.grid.glass, None);

        settings.apply_patch(&patch(r#"{"grid":{"match_plate":false}}"#), &plate);
        assert_eq!(settings.grid.glass.as_ref(), Some(&plate));
        settings.apply_patch(&patch(r#"{"grid":{"glass":{"radius":40}}}"#), &plate);
        assert_eq!(settings.grid_glass(&plate).radius, 40.0);
        assert_eq!(settings.grid_glass(&plate).background_opacity, 0.42);

        // Already own glass: a repeated "off" keeps the edits.
        settings.apply_patch(&patch(r#"{"grid":{"match_plate":false}}"#), &plate);
        assert_eq!(settings.grid_glass(&plate).radius, 40.0);

        settings.apply_patch(&patch(r#"{"grid":{"match_plate":true}}"#), &plate);
        assert_eq!(settings.grid.glass, None);
        assert_eq!(settings.grid_glass(&plate), &plate);

        // One patch can leave matching and edit the copy.
        settings.apply_patch(
            &patch(r#"{"grid":{"match_plate":false,"glass":{"background_opacity":0.6}}}"#),
            &plate,
        );
        assert_eq!(settings.grid_glass(&plate).background_opacity, 0.6);
        assert_eq!(settings.grid_glass(&plate).radius, plate.radius);
    }

    #[test]
    fn patches_are_sparse_normalized_and_strict() {
        let plate = PlateShapeSettings::default();
        let mut settings = StackSettings::default();
        settings.apply_patch(
            &patch(
                r##"{"grid":{"selection":"custom","selection_color":"#ff0000","selection_opacity":0.5},
                    "thumbnails":{"shadow":false,"frame_width":9},
                    "video":{"max_source_mb":null},"fan":{"bend":90},
                    "new_pins":{"view":"grid","grid_limit":30,"sort":"added"},"cache":{"preview_mib":256}}"##,
            ),
            &plate,
        );
        assert_eq!(settings.grid.selection, SelectionAccent::Custom);
        assert_eq!(settings.grid.selection_color, "#FF0000");
        assert_eq!(settings.grid.selection_opacity, 0.5);
        assert!(!settings.thumbnails.shadow);
        assert_eq!(settings.thumbnails.frame_width, 6.0);
        assert_eq!(settings.thumbnails.frame_opacity, 0.7);
        assert_eq!(settings.video.max_source_mb, None);
        assert!(settings.video.enabled);
        assert_eq!(settings.fan.bend, 90.0);
        assert_eq!(settings.new_pins.view, View::Grid);
        assert_eq!(
            (settings.new_pins.fan_limit, settings.new_pins.grid_limit),
            (8, 30)
        );
        assert_eq!(settings.new_pins.sort, Sort::Added);
        assert_eq!(settings.cache.preview_mib, 256);

        // Absent leaves the limit alone; a number sets it again.
        settings.apply_patch(&patch(r#"{"video":{"enabled":false}}"#), &plate);
        assert_eq!(settings.video.max_source_mb, None);
        settings.apply_patch(&patch(r#"{"video":{"max_source_mb":750}}"#), &plate);
        assert_eq!(settings.video.max_source_mb, Some(750));
        assert!(!settings.video.enabled);

        for bad in [
            r#"{"grids":{}}"#,
            r#"{"grid":{"accent":"white"}}"#,
            r#"{"grid":{"glass":{"radius_px":3}}}"#,
            r#"{"video":{"limit":3}}"#,
            r#"{"new_pins":{"view":"list"}}"#,
        ] {
            assert!(
                serde_json::from_str::<StackSettingsPatch>(bad).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn restores_return_one_group_or_all_to_the_baseline() {
        let plate = PlateShapeSettings::default();
        let baseline = StackSettings::default();
        let mut settings = StackSettings::default();
        settings.apply_patch(
            &patch(
                r#"{"grid":{"match_plate":false},"thumbnails":{"shadow":false},"fan":{"bend":20}}"#,
            ),
            &plate,
        );
        settings.reset(StackTarget::Thumbnails, &baseline);
        assert!(settings.thumbnails.shadow);
        assert!(settings.grid.glass.is_some());
        assert_eq!(settings.fan.bend, 20.0);
        settings.reset(StackTarget::Grid, &baseline);
        assert_eq!(settings.grid.glass, None);
        settings.reset(StackTarget::All, &baseline);
        assert_eq!(settings, baseline);
    }

    #[test]
    fn serialized_names_are_stable() {
        let value = serde_json::to_value(StackSettings::default()).unwrap();
        assert_eq!(value["grid"]["glass"], serde_json::Value::Null);
        assert_eq!(value["grid"]["selection"], "white");
        assert_eq!(value["video"]["max_source_mb"], 500);
        assert_eq!(value["new_pins"]["view"], "fan");
        assert_eq!(value["cache"]["preview_mib"], 64);
        let target: StackTarget = serde_json::from_str(r#""new_pins""#).unwrap();
        assert_eq!(target, StackTarget::NewPins);
    }
}
