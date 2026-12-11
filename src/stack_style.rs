//! What stack surfaces wear, as the helper receives it with an opening
//! (docs/stacks-settings.md). Settings change only while no stack is open:
//! Settings has keyboard focus, and losing it closes a stack.
use crate::config::stacks::{GridSettings, SelectionAccent, VideoSettings};
use serde_json::{json, Value};

/// White at this opacity is the default selection (user, 2026-09-27).
const WHITE_SELECTION_OPACITY: f64 = 0.2;
/// Breeze's accent, for a desktop that names none.
const FALLBACK_ACCENT: &str = "#3DAEE9";

/// The dock tooltip's shape and glass (Fan pills, the Grid's arrow), the Grid
/// panel's glass (the dock plate's unless the Grid has its own), the fill
/// behind selected Grid labels resolved to a colour and opacity, thumbnail
/// frames and shadow, what the folder adapter may preview of videos, the
/// Fan's curve and the preview cache's budget.
pub fn style(config: &crate::config::Config) -> Value {
    json!({
        "tooltip": &config.surfaces.tooltip,
        "plate": config.stacks.grid_glass(&config.surfaces.plate),
        "grid": selection(&config.stacks.grid, system_accent),
        "thumbnails": &config.stacks.thumbnails,
        "video": video(&config.stacks.video),
        "fan": &config.stacks.fan,
        "cache": &config.stacks.cache,
    })
}

/// The limit travels in bytes (megabytes are 10^6 bytes); null has none.
fn video(video: &VideoSettings) -> Value {
    json!({
        "enabled": video.enabled,
        "max_source_bytes": video.max_source_mb.map(|mb| u64::from(mb) * 1_000_000),
    })
}

fn selection(grid: &GridSettings, accent: impl FnOnce() -> String) -> Value {
    let (color, opacity) = match grid.selection {
        SelectionAccent::White => ("#FFFFFF".to_string(), WHITE_SELECTION_OPACITY),
        SelectionAccent::System => (accent(), 1.0),
        SelectionAccent::Custom => (grid.selection_color.clone(), grid.selection_opacity),
    };
    json!({"selection_color": color, "selection_opacity": opacity})
}

/// The desktop's accent colour from kdeglobals, read when a style is built,
/// so a changed accent reaches the next opening.
fn system_accent() -> String {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::Path::new(&home).join(".config"))
        });
    base.and_then(|base| std::fs::read_to_string(base.join("kdeglobals")).ok())
        .and_then(|text| accent_from_kdeglobals(&text))
        .unwrap_or_else(|| FALLBACK_ACCENT.to_string())
}

/// `[General] AccentColor`, which Plasma writes for a chosen or wallpaper
/// accent, else the colour scheme's selection background.
fn accent_from_kdeglobals(text: &str) -> Option<String> {
    let mut group = "";
    let (mut accent, mut selection) = (None, None);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            group = line;
        } else if let Some((key, value)) = line.split_once('=') {
            match (group, key.trim()) {
                ("[General]", "AccentColor") => accent = kde_color(value),
                ("[Colors:Selection]", "BackgroundNormal") => selection = kde_color(value),
                _ => {}
            }
        }
    }
    accent.or(selection)
}

/// KConfig colours: `r,g,b`, `r,g,b,a` or `#rrggbb`.
fn kde_color(value: &str) -> Option<String> {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix('#') {
        return (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| format!("#{}", hex.to_ascii_uppercase()));
    }
    let channels: Vec<u8> = value
        .split(',')
        .map(|part| part.trim().parse().ok())
        .collect::<Option<_>>()?;
    matches!(channels.len(), 3 | 4)
        .then(|| format!("#{:02X}{:02X}{:02X}", channels[0], channels[1], channels[2]))
}

/// The style the running helper has, so an opening carries one only when it
/// changed: unchanged openings send and restyle nothing.
#[derive(Default)]
pub struct SentStyle(Option<String>);

impl SentStyle {
    pub fn changed(&mut self, style: Value) -> Option<Value> {
        let text = style.to_string();
        (self.0.as_deref() != Some(text.as_str())).then(|| {
            self.0 = Some(text);
            style
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_wears_the_plate_until_the_grid_has_its_own_glass() {
        let mut config = crate::config::Config::default();
        config.stacks.grid.glass = None; // "Match dock plate"
        config.surfaces.plate.background_opacity = 0.42;
        config.surfaces.tooltip.background_opacity = 0.61;
        let matching = style(&config);
        assert_eq!(matching["plate"]["background_opacity"], 0.42);
        assert_eq!(matching["tooltip"]["background_opacity"], 0.61);
        let patch = serde_json::from_str(
            r#"{"grid":{"match_plate":false,"glass":{"background_opacity":0.55}}}"#,
        )
        .unwrap();
        let plate = config.surfaces.plate.clone();
        config.stacks.apply_patch(&patch, &plate);
        let own = style(&config);
        assert_eq!(own["plate"]["background_opacity"], 0.55);
        assert_eq!(own["plate"]["radius"], matching["plate"]["radius"]);
        assert_eq!(config.surfaces.plate.background_opacity, 0.42);
    }

    #[test]
    fn thumbnails_and_video_limits_travel_with_the_style() {
        let mut config = crate::config::Config::default();
        let defaults = style(&config);
        assert_eq!(defaults["thumbnails"]["frame_width"], 2.0);
        assert_eq!(defaults["thumbnails"]["frame_opacity"], 0.7);
        assert_eq!(defaults["thumbnails"]["shadow"], true);
        assert_eq!(
            defaults["video"],
            json!({"enabled": true, "max_source_bytes": 500_000_000u64})
        );
        config.stacks.video.enabled = false;
        config.stacks.video.max_source_mb = None;
        config.stacks.thumbnails.shadow = false;
        let changed = style(&config);
        assert_eq!(
            changed["video"],
            json!({"enabled": false, "max_source_bytes": null})
        );
        assert_eq!(changed["thumbnails"]["shadow"], false);
        config.stacks.video.max_source_mb = Some(100_000);
        assert_eq!(
            style(&config)["video"]["max_source_bytes"],
            100_000_000_000u64
        );
        assert_eq!(defaults["fan"]["bend"], 100.0);
        assert_eq!(defaults["cache"]["preview_mib"], 64);
    }

    #[test]
    fn selection_resolves_to_a_colour_and_opacity() {
        let mut grid = GridSettings::default();
        let unused = || panic!("only the system accent reads kdeglobals");
        assert_eq!(
            selection(&grid, unused),
            json!({"selection_color": "#FFFFFF", "selection_opacity": 0.2})
        );
        grid.selection = SelectionAccent::Custom;
        grid.selection_color = "#067CE2".into();
        grid.selection_opacity = 0.8;
        assert_eq!(
            selection(&grid, unused),
            json!({"selection_color": "#067CE2", "selection_opacity": 0.8})
        );
        grid.selection = SelectionAccent::System;
        assert_eq!(
            selection(&grid, || "#686B6F".into()),
            json!({"selection_color": "#686B6F", "selection_opacity": 1.0})
        );
    }

    #[test]
    fn the_accent_comes_from_kdeglobals() {
        let both = "[Colors:Selection]\nBackgroundAlternate=1,2,3\nBackgroundNormal=80,82,84\n\n\
                    [General]\nAccentColor=104,107,111\nColorScheme=Zephyr\n";
        assert_eq!(accent_from_kdeglobals(both).as_deref(), Some("#686B6F"));
        let scheme_only =
            "[General]\nColorScheme=Breeze\n[Colors:Selection]\nBackgroundNormal=61,174,233\n";
        assert_eq!(
            accent_from_kdeglobals(scheme_only).as_deref(),
            Some("#3DAEE9")
        );
        // The key must sit in its own group.
        let elsewhere = "[Colors:View]\nBackgroundNormal=1,1,1\nAccentColor=2,2,2\n";
        assert_eq!(accent_from_kdeglobals(elsewhere), None);
        assert_eq!(kde_color(" 1, 2 ,255,128"), Some("#0102FF".into()));
        assert_eq!(kde_color("#a1b2c3"), Some("#A1B2C3".into()));
        for bad in ["", "1,2", "1,2,300", "#abc", "red"] {
            assert_eq!(kde_color(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_opening_carries_the_style_only_when_it_changed() {
        let mut sent = SentStyle::default();
        let first = json!({"tooltip":{"radius":5}, "plate":{"radius":28}});
        assert_eq!(sent.changed(first.clone()), Some(first.clone()));
        assert_eq!(sent.changed(first.clone()), None);
        let second = json!({"tooltip":{"radius":6}, "plate":{"radius":28}});
        assert_eq!(sent.changed(second.clone()), Some(second));
        assert_eq!(sent.changed(first.clone()), Some(first.clone()));
        // A respawned helper starts without one.
        sent = SentStyle::default();
        assert_eq!(sent.changed(first.clone()), Some(first));
    }
}
