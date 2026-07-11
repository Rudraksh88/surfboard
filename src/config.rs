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
        }
    }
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
    config
}

pub fn save(config: &Config) {
    let path = path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(config) {
        let _ = std::fs::write(path, json);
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
}
