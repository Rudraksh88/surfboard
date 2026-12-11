//! Preset interchange file (roadmap item 1): the JSON a preset is exported to
//! and imported from.
//!
//! The payload is exactly what `SettingsPreset::settings` already serializes.
//! Every `DockSettings` field is `#[serde(default)]` and every enum key falls
//! back to its default instead of failing the parse, so an older, newer-keyed,
//! or hand-edited payload still loads and `normalize()` then clamps it into
//! range. Validation is therefore an *envelope* question — which is all
//! `decode` asks — rather than a field-by-field schema walk that would reject
//! files the dock could happily run.

use crate::config::DockSettings;
use crate::pins::PortablePin;

/// Bumped only for a payload change that serde defaults cannot absorb. A file
/// from the future is refused outright rather than silently half-read.
pub const FORMAT_VERSION: u64 = 1;

/// Envelope key. Its presence is what makes a JSON file *ours*.
const FORMAT_KEY: &str = "surfboard_preset";

/// A decoded file: the name it wants (possibly empty — the caller falls back
/// to the file stem) and its normalized settings.
#[derive(Debug)]
pub struct ImportedPreset {
    pub name: String,
    pub settings: DockSettings,
    /// Present only when the exporter explicitly opted to share its pins.
    /// Validation against the recipient's installed applications happens in
    /// the import flow, not while decoding the portable envelope.
    pub pins: Option<Vec<PortablePin>>,
    /// The app version that wrote the file, when it says. Empty for a
    /// hand-written one — it is provenance, not a compatibility gate.
    pub app_version: String,
}

/// Serialize one preset. Pretty-printed: the file is a thing people put in a
/// dotfiles repo and diff.
pub fn encode(name: &str, settings: &DockSettings) -> String {
    encode_export(name, settings, None)
}

/// Serialize an interchange file, optionally carrying the portable pin list.
/// `None` omits the key entirely, keeping ordinary saved/exported presets byte
/// compatible with the settings-only format. `Some([])` is meaningful: the
/// exporter explicitly included an empty dock.
pub fn encode_export(
    name: &str,
    settings: &DockSettings,
    pins: Option<&[PortablePin]>,
) -> String {
    let mut payload = serde_json::json!({
        FORMAT_KEY: FORMAT_VERSION,
        "name": name,
        "app_version": env!("CARGO_PKG_VERSION"),
        "settings": settings,
    });
    if let Some(pins) = pins {
        payload["pins"] = serde_json::to_value(pins).unwrap_or_else(|_| serde_json::json!([]));
    }
    let mut text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".into());
    text.push('\n');
    text
}

/// Parse a file the user picked. Errors are the exact one-line strings the
/// dialog's single error slot shows, so they stay short and blame the file,
/// not the parser.
pub fn decode(raw: &str) -> Result<ImportedPreset, String> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|_| "That file isn’t valid JSON.".to_string())?;
    let object = value
        .as_object()
        .ok_or_else(|| "Not a Surfboard preset file.".to_string())?;
    let version = object
        .get(FORMAT_KEY)
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| "Not a Surfboard preset file.".to_string())?;
    if version > FORMAT_VERSION {
        return Err("This preset needs a newer version of Surfboard.".into());
    }
    let settings = object
        .get("settings")
        .filter(|settings| settings.is_object())
        .ok_or_else(|| "Not a Surfboard preset file.".to_string())?;
    let mut settings: DockSettings = serde_json::from_value(settings.clone())
        .map_err(|_| "That preset file is damaged.".to_string())?;
    settings.normalize();
    let text_field = |key: &str| {
        object
            .get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let pins = object
        .get("pins")
        .filter(|pins| !pins.is_null())
        .map(|pins| {
            serde_json::from_value::<Vec<PortablePin>>(pins.clone())
                .map_err(|_| "That preset file has a damaged pin list.".to_string())
        })
        .transpose()?;
    Ok(ImportedPreset {
        name: text_field("name"),
        app_version: text_field("app_version"),
        settings,
        pins,
    })
}

/// Suggested chooser filename. `.surfboard.json` keeps the double-click
/// association with a JSON viewer while still reading as ours in a folder.
pub fn suggested_file_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let safe = safe.trim().trim_matches('.').trim();
    if safe.is_empty() {
        "preset.surfboard.json".into()
    } else {
        format!("{safe}.surfboard.json")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DockSettings {
        let mut settings = DockSettings::default();
        settings.layout.icon_size = 64.0;
        settings.behavior.tooltip_enabled = !settings.behavior.tooltip_enabled;
        settings
    }

    #[test]
    fn round_trips_through_the_envelope() {
        let text = encode("Night", &sample());
        let decoded = decode(&text).unwrap();
        assert_eq!(decoded.name, "Night");
        assert_eq!(decoded.app_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(decoded.settings, sample());
        assert!(decoded.pins.is_none());
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn optional_pins_round_trip_without_changing_the_format_version() {
        let pins = vec![PortablePin {
            kind: "app".into(),
            app_id: Some("org.example.App".into()),
            name: None,
            icon: None,
            match_spec: None,
        }];
        let text = encode_export("Shared", &sample(), Some(&pins));
        let decoded = decode(&text).unwrap();

        assert_eq!(decoded.pins.as_ref().map(Vec::len), Some(1));
        assert_eq!(decoded.pins.unwrap()[0].app_id.as_deref(), Some("org.example.App"));
        assert!(text.contains("\"surfboard_preset\": 1"));
    }

    #[test]
    fn a_partial_payload_fills_in_from_defaults_and_ignores_unknown_keys() {
        let decoded = decode(
            r#"{"surfboard_preset":1,"name":"Sparse",
                "settings":{"layout":{"icon_size":72},"not_a_setting":{"x":1}}}"#,
        )
        .unwrap();
        assert_eq!(decoded.settings.layout.icon_size, 72.0);
        assert_eq!(
            decoded.settings.behavior,
            crate::config::BehaviorSettings::default(),
            "untouched sections take the fill-in defaults, not the factory look"
        );
    }

    #[test]
    fn out_of_range_values_are_clamped_rather_than_rejected() {
        let decoded =
            decode(r#"{"surfboard_preset":1,"name":"Huge","settings":{"layout":{"icon_size":9000}}}"#)
                .unwrap();
        assert!(
            decoded.settings.layout.icon_size < 9000.0,
            "normalize() runs before the preset is handed back"
        );
    }

    #[test]
    fn files_that_are_not_ours_are_refused_by_the_envelope() {
        assert_eq!(
            decode("not json at all").unwrap_err(),
            "That file isn’t valid JSON."
        );
        assert!(decode("[]").is_err());
        assert!(decode(r#"{"name":"Night","settings":{}}"#).is_err());
        assert_eq!(
            decode(r#"{"surfboard_preset":99,"name":"Future","settings":{}}"#).unwrap_err(),
            "This preset needs a newer version of Surfboard."
        );
        assert_eq!(
            decode(r#"{"surfboard_preset":1,"name":"Bad","settings":{"layout":{"icon_size":"big"}}}"#)
                .unwrap_err(),
            "That preset file is damaged."
        );
        assert_eq!(
            decode(r#"{"surfboard_preset":1,"settings":{},"pins":"not-a-list"}"#)
                .unwrap_err(),
            "That preset file has a damaged pin list."
        );
    }

    #[test]
    fn suggested_names_survive_hostile_preset_names() {
        assert_eq!(suggested_file_name("Night"), "Night.surfboard.json");
        assert_eq!(suggested_file_name("a/b:c"), "a-b-c.surfboard.json");
        assert_eq!(suggested_file_name("   "), "preset.surfboard.json");
        assert_eq!(suggested_file_name("..."), "preset.surfboard.json");
    }
}
