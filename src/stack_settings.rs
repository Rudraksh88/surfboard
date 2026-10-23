//! Per-folder presentation preferences. Persistence precedes live publication.
use crate::pins::Pin;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum View {
    #[default]
    Fan,
    Grid,
}

/// Sort by, as macOS's Dock offers it: dates newest first, Name and Kind A
/// to Z (`surfboard-stack-folder --sort`). Date Modified is what folders
/// have always shown.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Name,
    Added,
    #[default]
    Modified,
    Created,
    Kind,
}

impl Sort {
    /// Unknown or missing values (a newer build's sort) read as the default.
    pub fn lenient(value: &serde_json::Value) -> Self {
        serde_json::from_value(value.clone()).unwrap_or_default()
    }

    /// The name the open message and the adapter's `--sort` use.
    pub fn name(self) -> &'static str {
        match self {
            Sort::Name => "name",
            Sort::Added => "added",
            Sort::Modified => "modified",
            Sort::Created => "created",
            Sort::Kind => "kind",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
pub struct Settings {
    pub view: View,
    /// None follows the selected view's default (Fan 8, Grid 50).
    pub limit: Option<u8>,
    pub sort: Sort,
    /// The sort's order turned round (oldest first, Z to A). Changing the
    /// sort starts it over in its natural order.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reversed: bool,
}

/// Hand-written and lenient because these settings live inside the pins file:
/// a derived impl would reject the whole store over one unknown field value,
/// e.g. a view added by a newer build. Unknown views fall back to Fan, a
/// limit outside 1..=50 (zero, negative, non-integer) to the view's default
/// and an unknown sort to Date Modified.
impl<'de> Deserialize<'de> for Settings {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(Self {
            view: if value["view"] == "grid" {
                View::Grid
            } else {
                View::Fan
            },
            limit: value["limit"]
                .as_u64()
                .filter(|n| (1..=50).contains(n))
                .map(|n| n as u8),
            sort: Sort::lenient(&value["sort"]),
            reversed: value["reversed"] == true,
        })
    }
}

impl Settings {
    /// No stored limit follows Settings → Stacks → New folders' default for
    /// the view (8 for Fan, 50 for Grid unless changed).
    pub fn effective_limit(self, defaults: &crate::config::stacks::PinDefaults) -> u8 {
        self.limit
            .unwrap_or(match self.view {
                View::Fan => defaults.fan_limit,
                View::Grid => defaults.grid_limit,
            })
            .clamp(1, 50)
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "setting", content = "value", rename_all = "lowercase")]
pub enum Change {
    View(View),
    Limit(Option<u8>),
    Sort(Sort),
    Reversed(bool),
}

pub fn update(pins: &mut Vec<Pin>, id: &str, change: &Change) -> Result<(), String> {
    update_with(pins, id, change, crate::pins::save_checked)
}

fn update_with(
    pins: &mut Vec<Pin>,
    id: &str,
    change: &Change,
    save: impl FnOnce(&[Pin]) -> Result<(), String>,
) -> Result<(), String> {
    let mut next = pins.clone();
    let pin = next
        .iter_mut()
        .find(|p| p.id == id && p.folder_path().is_some())
        .ok_or("Folder pin no longer exists")?;
    let mut settings = pin.stack.unwrap_or_default();
    match *change {
        Change::View(view) => settings.view = view,
        Change::Limit(limit) => {
            if limit.is_some_and(|n| !(1..=50).contains(&n)) {
                return Err("Item limit must be between 1 and 50".into());
            }
            settings.limit = limit;
        }
        Change::Sort(sort) => {
            if settings.sort != sort {
                settings.sort = sort;
                settings.reversed = false;
            }
        }
        Change::Reversed(reversed) => settings.reversed = reversed,
    }
    pin.stack = Some(settings);
    save(&next)?;
    *pins = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_defaults_and_saved_values_are_bounded() {
        let pin: Pin =
            serde_json::from_str(r#"{"id":"old","kind":"folder","source":{"path":"/tmp"}}"#)
                .unwrap();
        assert_eq!(pin.stack.unwrap_or_default().effective_limit(&Default::default()), 8);
        for (json, view, limit) in [
            (r#"{"view":"grid"}"#, View::Grid, 50),
            (r#"{"view":"grid","limit":20}"#, View::Grid, 20),
            (r#"{"view":"future","limit":0}"#, View::Fan, 8),
            (r#"{"limit":51}"#, View::Fan, 8),
            (r#"{"limit":-3}"#, View::Fan, 8),
            (r#"{"limit":12.5}"#, View::Fan, 8),
            (r#"{"view":"grid","limit":900}"#, View::Grid, 50),
            (r#"{"view":"grid","limit":"bad"}"#, View::Grid, 50),
        ] {
            let settings: Settings = serde_json::from_str(json).unwrap();
            assert_eq!(settings.view, view);
            assert_eq!(settings.effective_limit(&Default::default()), limit);
        }
    }

    #[test]
    fn the_default_limit_follows_the_settings() {
        let defaults = crate::config::stacks::PinDefaults {
            fan_limit: 12,
            grid_limit: 30,
            ..Default::default()
        };
        let fan = Settings::default();
        let grid = Settings { view: View::Grid, ..Default::default() };
        assert_eq!(fan.effective_limit(&defaults), 12);
        assert_eq!(grid.effective_limit(&defaults), 30);
        let explicit = Settings { view: View::Grid, limit: Some(5), ..Default::default() };
        assert_eq!(explicit.effective_limit(&defaults), 5);
    }

    #[test]
    fn updates_persist_independently_and_failed_saves_leave_live_state_unchanged() {
        let mut pins = vec![
            crate::pins::folder_pin("/first"),
            crate::pins::folder_pin("/second"),
        ];
        let id = pins[0].id.clone();
        let path = std::env::temp_dir().join(format!(
            "surfboard-stack-settings-{}.json",
            std::process::id()
        ));
        let save = |pins: &[Pin]| {
            std::fs::write(&path, serde_json::to_vec(pins).unwrap()).map_err(|e| e.to_string())
        };
        update_with(&mut pins, &id, &Change::View(View::Grid), save).unwrap();
        assert_eq!(pins[0].stack.unwrap().effective_limit(&Default::default()), 50);
        update_with(&mut pins, &id, &Change::Limit(Some(20)), save).unwrap();
        let mut loaded: Vec<Pin> = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(loaded[0].id, id);
        assert_eq!(
            loaded[0].stack.unwrap(),
            Settings {
                view: View::Grid,
                limit: Some(20),
                sort: Sort::Modified,
                reversed: false,
            }
        );
        assert!(loaded[1].stack.is_none());
        update_with(&mut loaded, &id, &Change::View(View::Fan), save).unwrap();
        assert_eq!(loaded[0].stack.unwrap().effective_limit(&Default::default()), 20);
        let before = serde_json::to_string(&loaded).unwrap();
        assert!(
            update_with(&mut loaded, &id, &Change::Limit(Some(5)), |_| Err(
                "disk full".into()
            ))
            .is_err()
        );
        assert_eq!(serde_json::to_string(&loaded).unwrap(), before);
        for limit in [0, 51, 255] {
            assert!(
                update_with(&mut loaded, &id, &Change::Limit(Some(limit)), |_| panic!(
                    "must not save"
                ))
                .is_err()
            );
        }
        assert!(update_with(
            &mut loaded,
            "deleted-pin",
            &Change::Limit(None),
            |_| panic!("must not save")
        )
        .is_err());
        update_with(&mut loaded, &id, &Change::Limit(None), save).unwrap();
        assert_eq!(loaded[0].stack.unwrap().effective_limit(&Default::default()), 8);
        update_with(&mut loaded, &id, &Change::Sort(Sort::Added), save).unwrap();
        let saved: Vec<Pin> = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved[0].stack.unwrap().sort, Sort::Added);
        assert_eq!(saved[0].stack.unwrap().view, View::Fan);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_reversed_order_lasts_until_the_sort_changes() {
        let mut pins = vec![crate::pins::folder_pin("/folder")];
        let id = pins[0].id.clone();
        let save = |_: &[Pin]| Ok(());
        let change: Change =
            serde_json::from_str(r#"{"setting":"reversed","value":true}"#).unwrap();
        update_with(&mut pins, &id, &change, save).unwrap();
        assert!(pins[0].stack.unwrap().reversed);
        // Picking the same sort again keeps it; another starts over.
        update_with(&mut pins, &id, &Change::Sort(Sort::Modified), save).unwrap();
        assert!(pins[0].stack.unwrap().reversed);
        update_with(&mut pins, &id, &Change::Sort(Sort::Name), save).unwrap();
        assert!(!pins[0].stack.unwrap().reversed);
        // Stored only when set; anything but true reads as the natural order.
        let natural = serde_json::to_value(Settings::default()).unwrap();
        assert!(natural.get("reversed").is_none());
        let reversed = Settings {
            reversed: true,
            ..Default::default()
        };
        assert_eq!(serde_json::to_value(reversed).unwrap()["reversed"], true);
        for (json, expected) in [
            (r#"{"reversed":true}"#, true),
            (r#"{"reversed":"yes"}"#, false),
            (r#"{}"#, false),
        ] {
            assert_eq!(
                serde_json::from_str::<Settings>(json).unwrap().reversed,
                expected,
                "{json}"
            );
        }
    }

    #[test]
    fn sorts_read_leniently_and_change_by_name() {
        for (json, sort) in [
            (r#"{}"#, Sort::Modified),
            (r#"{"sort":"name"}"#, Sort::Name),
            (r#"{"sort":"added"}"#, Sort::Added),
            (r#"{"sort":"created"}"#, Sort::Created),
            (r#"{"sort":"kind","view":"grid"}"#, Sort::Kind),
            (r#"{"sort":"size"}"#, Sort::Modified),
            (r#"{"sort":3}"#, Sort::Modified),
        ] {
            assert_eq!(
                serde_json::from_str::<Settings>(json).unwrap().sort,
                sort,
                "{json}"
            );
        }
        let change: Change = serde_json::from_str(r#"{"setting":"sort","value":"kind"}"#).unwrap();
        assert!(matches!(change, Change::Sort(Sort::Kind)));
        assert!(serde_json::from_str::<Change>(r#"{"setting":"sort","value":"size"}"#).is_err());
        assert_eq!(
            serde_json::to_value(Settings {
                sort: Sort::Created,
                ..Default::default()
            })
            .unwrap()["sort"],
            "created"
        );
    }
}
