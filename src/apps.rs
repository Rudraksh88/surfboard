//! app_id -> display name + themed icon (as a data URI the WebView can render).
//!
//! Loads the matching .desktop from disk for the human name and icon key, then
//! resolves the icon through the freedesktop icon theme. Results are cached per
//! app_id; icons are inlined as base64 data URIs so the http(s)-origin WebView
//! can show them without cross-scheme file:// loads.

use std::collections::HashMap;
use std::path::PathBuf;

use base64::prelude::*;
use freedesktop_desktop_entry::{get_languages_from_env, DesktopEntry};

use crate::wl::Task;

const ICON_SIZE: u16 = 48;

/// A pinned app (may have no running window).
#[derive(serde::Serialize)]
pub struct PinInfo {
    pub app_id: String,
    pub name: String,
    pub icon: Option<String>,
}

/// A task enriched for the frontend.
#[derive(serde::Serialize)]
pub struct UiTask {
    pub uuid: String,
    pub title: String,
    pub app_id: String,
    pub name: String,
    pub icon: Option<String>, // data URI
    pub active: bool,
    pub minimized: bool,
}

pub struct Resolver {
    theme: String,
    locales: Vec<String>,
    cache: HashMap<String, (String, Option<String>)>,
}

impl Resolver {
    pub fn new() -> Self {
        Self {
            theme: current_icon_theme(),
            locales: get_languages_from_env(),
            cache: HashMap::new(),
        }
    }

    pub fn pin_info(&mut self, app_id: &str) -> PinInfo {
        let (name, icon) = self.lookup(app_id);
        PinInfo {
            app_id: app_id.to_string(),
            name,
            icon,
        }
    }

    pub fn enrich(&mut self, t: &Task) -> UiTask {
        let (name, icon) = self.lookup(&t.app_id);
        UiTask {
            uuid: t.uuid.clone(),
            title: t.title.clone(),
            app_id: t.app_id.clone(),
            name,
            icon,
            active: t.active,
            minimized: t.minimized,
        }
    }

    fn lookup(&mut self, app_id: &str) -> (String, Option<String>) {
        if app_id.is_empty() {
            return ("Window".to_string(), None);
        }
        if let Some(v) = self.cache.get(app_id) {
            return v.clone();
        }

        let entry = find_desktop(app_id, &self.locales);
        let name = entry
            .as_ref()
            .and_then(|e| e.name(&self.locales))
            .map(|c| c.to_string())
            .unwrap_or_else(|| app_id.to_string());
        let icon_key = entry
            .as_ref()
            .and_then(|e| e.icon())
            .map(str::to_string)
            .unwrap_or_else(|| app_id.to_string());
        let icon = resolve_icon(&icon_key, &self.theme);

        let v = (name, icon);
        self.cache.insert(app_id.to_string(), v.clone());
        v
    }
}

fn app_dirs() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_default();
    let data_home =
        std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share"));
    let data_dirs =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());

    let mut dirs = vec![PathBuf::from(data_home).join("applications")];
    dirs.extend(data_dirs.split(':').map(|d| PathBuf::from(d).join("applications")));
    dirs
}

fn find_desktop(app_id: &str, locales: &[String]) -> Option<DesktopEntry> {
    app_dirs().into_iter().find_map(|dir| {
        let path = dir.join(format!("{app_id}.desktop"));
        path.exists()
            .then(|| DesktopEntry::from_path(path, Some(locales)).ok())
            .flatten()
    })
}

fn resolve_icon(key: &str, theme: &str) -> Option<String> {
    let path = if key.starts_with('/') {
        PathBuf::from(key)
    } else {
        freedesktop_icons::lookup(key)
            .with_size(ICON_SIZE)
            .with_theme(theme)
            .with_cache()
            .find()?
    };

    let mime = match path.extension().and_then(|e| e.to_str()) {
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        _ => return None, // skip xpm and friends the WebView can't render
    };
    let bytes = std::fs::read(&path).ok()?;
    Some(format!("data:{mime};base64,{}", BASE64_STANDARD.encode(bytes)))
}

/// Current Plasma icon theme from kdeglobals [Icons] Theme=, else "breeze".
fn current_icon_theme() -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let cfg = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    let text = match std::fs::read_to_string(PathBuf::from(cfg).join("kdeglobals")) {
        Ok(t) => t,
        Err(_) => return "breeze".to_string(),
    };

    let mut in_icons = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_icons = l == "[Icons]";
        } else if in_icons {
            if let Some(v) = l.strip_prefix("Theme=") {
                return v.trim().to_string();
            }
        }
    }
    "breeze".to_string()
}
