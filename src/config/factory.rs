//! Factory defaults: what a new install starts with, and what Restore
//! defaults returns to (`Config::default()`).
//!
//! The defaults beside each field (config.rs, stacks.rs) fill in whatever a
//! saved config or preset lacks, so they keep the values each field had when
//! it arrived: a preset from before the Grid had its own glass still wears the
//! plate's, and one from before the popup's corner setting keeps its corner.
//! The look a new install gets is set here, on top of them.

use super::{Config, PlateShapeSettings};

pub(super) fn apply(config: &mut Config) {
    let plate = &mut config.surfaces.plate;
    plate.radius = 32.0;
    plate.k = 0.757;
    plate.outline_style = "glass".to_string();
    plate.glass_deep_depth = 26.0;
    plate.glass_deep_light = 0.064;
    plate.glass_rim_depth = 1.0;
    plate.glass_rim_light = 0.322;
    plate.glass_outer_width = 0.64;
    plate.glass_outer_opacity = 0.48;
    let plate = plate.clone();

    let tooltip = &mut config.surfaces.tooltip;
    tooltip.radius = 6.0;
    tooltip.glass_radius = 16.0;
    tooltip.k = 0.6073;
    tooltip.background_color = "#D1D1D6".to_string();
    tooltip.background_opacity = 0.08;
    tooltip.outline_style = "glass".to_string();
    tooltip.glass_deep_depth = 5.7;
    tooltip.glass_deep_light = 0.038;
    tooltip.glass_rim_depth = 0.8;
    tooltip.glass_rim_light = 0.208;
    tooltip.glass_outer_opacity = 0.32;
    // No pointer under the window previews: without a blur effect that
    // follows the shape (Better Blur RX), KWin blurs its box as a block.
    tooltip.arrow_height = 0.0;
    tooltip.arrow_half = 8.0;
    tooltip.shoulder = 4.8;
    tooltip.tip_radius = 3.0;
    tooltip.padding_x = 16.0;
    tooltip.padding_y = 7.0;

    let badge = &mut config.surfaces.counter_badge;
    badge.size = 24.0;
    badge.font_size = 13.0;
    badge.background_color = "#BC3535".to_string();
    badge.text_color = "#FFFFFF".to_string();
    badge.outline_color = "#BC3535".to_string();

    let layout = &mut config.layout;
    layout.icon_size = 56.0;
    layout.max_zoom = 2.2;
    layout.falloff_radius = 185.0;
    layout.tile_gap = 10.0;
    layout.side_padding = 12.0;
    layout.top_padding = 12.0;
    layout.indicator_size = 5.0;
    layout.floating_margin = 4.0;
    layout.reserved_top_clearance = 4.0;

    config.behavior.tooltip_offset_px = -4;

    let previews = &mut config.window_previews;
    previews.thumbnail_width = 333.0;
    previews.thumbnail_height = 210.0;
    previews.corner_radius = 19.0;
    previews.glass = Some(PlateShapeSettings {
        background_color: "#222222".to_string(),
        glass_deep_depth: 22.0,
        glass_deep_light: 0.041,
        glass_rim_depth: 2.0,
        glass_rim_light: 0.16,
        glass_outer_width: 0.9,
        glass_outer_opacity: 0.45,
        glass_outer_center_strength: 0.5,
        glass_outer_corner_reach: 0.64,
        ..plate.clone()
    });

    let grid = &mut config.stacks.grid;
    grid.selection_color = "#0C61B7".to_string();
    grid.glass = Some(PlateShapeSettings {
        background_color: "#222222".to_string(),
        glass_deep_depth: 30.7,
        glass_deep_light: 0.04,
        glass_rim_light: 0.328,
        glass_outer_width: 1.0,
        glass_outer_opacity: 0.25,
        ..plate
    });
    config.stacks.fan.bend = 100.0;
}

#[cfg(test)]
mod tests {
    use super::super::{Config, DockSettings};

    #[test]
    fn a_new_install_gets_the_factory_look() {
        let config = Config::default();
        assert_eq!(config.layout.icon_size, 56.0);
        assert_eq!(config.surfaces.plate.outline_style, "glass");
        assert_eq!(config.surfaces.tooltip.arrow_height, 0.0);
        assert!(config.window_previews.glass.is_some() && config.stacks.grid.glass.is_some());
        assert_eq!(DockSettings::default(), DockSettings::from(&config));
    }

    #[test]
    fn saved_configs_and_presets_fill_gaps_with_the_old_values() {
        let saved: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(saved.layout.icon_size, 50.0);
        assert_eq!(saved.surfaces.tooltip.arrow_height, 8.0);
        // From before the popup and the Grid had glass of their own.
        assert_eq!(saved.window_previews.glass, None);
        assert_eq!(saved.window_previews.corner_radius, 10.0);
        assert_eq!(saved.stacks.grid.glass, None);
    }

    #[test]
    fn the_factory_look_is_already_normal() {
        let mut config = Config::default();
        let before = DockSettings::from(&config);
        config.normalize();
        assert_eq!(DockSettings::from(&config), before);
    }
}
