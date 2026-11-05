//! app_id -> display name + themed icon (as the icon file's URL).
//!
//! Loads the matching .desktop from disk for the human name and icon key, then
//! resolves the icon through the freedesktop icon theme. Results are cached per
//! app_id. An icon is handed over as its file's `file://` URL, checked but not
//! read, which the dock's icon masters (src/dock_icons.rs), the Settings
//! catalog (src/settings_icons.rs) and the edit dialog read when they render
//! it. Only a pasted override stays a `data:` URL. Until release 108 every icon
//! was inlined as base64 and the host held about 19 MiB of it (measured).

use std::collections::HashMap;
use std::path::PathBuf;

use gtk4::glib;

use freedesktop_desktop_entry::{get_languages_from_env, DesktopEntry};

use crate::wl::{Task, SETTINGS_APP_ID};

// Lookup size for theme icons. Most themes resolve to SVG (crisp at any tile
// size), but PNG-only icons hand the frontend this exact raster — which is
// rendered at FACE_MAX (base icon size + magnification bump) times the display
// scale. Max icon size at max zoom measures ~256 device px, so 512 keeps a 2x
// margin; themes without a 512 entry still return their nearest size.
const ICON_SIZE: u16 = 512;
pub(crate) const MAX_ICON_BYTES: u64 = 8 * 1024 * 1024;

/// A task enriched for the frontend.
#[derive(serde::Serialize)]
pub struct UiTask {
    pub uuid: String,
    pub title: String,
    pub app_id: String,
    pub name: String,
    pub icon: Option<String>, // file URL (or a pasted data URL)
    pub active: bool,
    pub minimized: bool,
}

pub struct Resolver {
    theme: String,
    locales: Vec<String>,
    cache: HashMap<String, (String, Option<String>)>,
    override_cache: HashMap<String, Result<String, String>>,
}

impl Resolver {
    pub fn new() -> Self {
        Self {
            theme: current_icon_theme(),
            locales: get_languages_from_env(),
            cache: HashMap::new(),
            override_cache: HashMap::new(),
        }
    }

    /// (display name, themed icon URL) for an app_id — used to enrich both
    /// running-app meta and app-kind pins.
    pub fn meta(&mut self, app_id: &str) -> (String, Option<String>) {
        self.lookup(app_id)
    }

    /// Whether the app's desktop entry declares `SingleMainWindow=true` — the
    /// app has one main window and won't open another, so launch verbs read
    /// "Open" rather than "New Window".
    pub fn single_main_window(&self, app_id: &str) -> bool {
        find_desktop(app_id, &self.locales)
            .map(|entry| entry.single_main_window())
            .unwrap_or(false)
    }

    /// Whether the app's desktop entry declares `FileManager` in Categories —
    /// the plasmoid's gate for the Places menu (context-menu slice 4).
    pub fn is_file_manager(&self, app_id: &str) -> bool {
        find_desktop(app_id, &self.locales)
            .and_then(|entry| {
                entry
                    .categories()
                    .map(|cats| cats.iter().any(|c| c.trim() == "FileManager"))
            })
            .unwrap_or(false)
    }

    pub fn desktop_actions(&self, app_id: &str) -> Vec<(String, String, Option<String>)> {
        let Some(entry) = find_desktop(app_id, &self.locales) else {
            return Vec::new();
        };
        let Some(actions) = entry.actions() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for action in actions.into_iter().map(str::trim).filter(|action| !action.is_empty()) {
            if entry.action_exec(action).is_none() || out.iter().any(|(id, _, _)| id == action) {
                continue;
            }
            let label = entry
                .action_name(action, &self.locales)
                .map(|name| name.to_string())
                .unwrap_or_else(|| action.to_string());
            let icon = entry
                .action_entry(action, "Icon")
                .map(str::trim)
                .filter(|icon| !icon.is_empty())
                .map(str::to_string);
            out.push((action.to_string(), label, icon));
        }
        out
    }

    /// Resolve and cache a pin icon override. Cache invalidation is explicit so a
    /// path/theme icon remains stable until the user requests a reload.
    pub fn resolve_icon_override(&mut self, src: &str, value: &str) -> Result<String, String> {
        if src == "dataurl" {
            return validate_data_url(value);
        }
        let key = override_cache_key(src, value);
        if let Some(result) = self.override_cache.get(&key) {
            return result.clone();
        }
        let result = match src {
            "path" => {
                let path = PathBuf::from(value);
                if !path.is_absolute() {
                    Err("Icon path must be absolute".to_string())
                } else {
                    icon_url(&path)
                }
            }
            "theme" => {
                if value.trim().is_empty() {
                    Err("Theme icon name cannot be empty".to_string())
                } else {
                    let path = freedesktop_icons::lookup(value)
                        .with_size(ICON_SIZE)
                        .with_theme(&self.theme)
                        .with_cache()
                        .find()
                        .ok_or_else(|| format!("Theme icon '{value}' was not found"));
                    path.and_then(|path| icon_url(&path))
                }
            }
            _ => Err("Unsupported icon source".to_string()),
        };
        if result.is_ok() {
            self.override_cache.insert(key, result.clone());
        }
        result
    }

    pub fn invalidate_icon_override(&mut self, src: &str, value: &str) {
        self.override_cache.remove(&override_cache_key(src, value));
        if src == "theme" {
            self.theme = current_icon_theme();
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

        if app_id == SETTINGS_APP_ID {
            // Prefer the real app icon: installed hicolor entry first, then the
            // dev tree's asset; the generic preferences icons are a last resort.
            let v = (
                "Surfboard Settings".to_string(),
                resolve_icon("surfboard", &self.theme)
                    .or_else(dev_tree_app_icon)
                    .or_else(|| resolve_icon("preferences-system", &self.theme))
                    .or_else(|| resolve_icon("preferences-desktop", &self.theme)),
            );
            self.cache.insert(app_id.to_string(), v.clone());
            return v;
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

/// Whether a portable desktop-file id resolves on this machine. Preset pin
/// imports use the same relaxed freedesktop parser as presentation lookup, so
/// KDE-authored entries are not rejected merely because their groups were
/// sorted into an order GLib dislikes.
pub fn desktop_entry_exists(app_id: &str) -> bool {
    find_desktop(app_id, &[]).is_some()
}

/// Identity hints contributed by a pin's desktop entry. StartupWMClass and the
/// Exec argv0 may bridge desktop ids to live windows; `alias_for` marks entries
/// that merely route into another application and therefore cannot own its
/// windows.
#[derive(Clone, Default)]
pub struct EntryIdentity {
    pub wm_class: Option<String>,
    pub exec_base: Option<String>,
    pub alias_for: Option<String>,
}

impl EntryIdentity {
    /// Executable identity a launcher may safely share with the window it
    /// opens. Entries without a WM class (KCM launchers such as
    /// `kcm_bluetooth` -> `systemsettings`) need this bridge. If an entry
    /// declares a distinct class, that class is authoritative: exposing the
    /// shared host executable would cross-match browser PWAs/profiles.
    pub fn launch_exec_alias(&self, app_id: &str) -> Option<&str> {
        let exec = self.exec_base.as_deref()?;
        let Some(wm_class) = self.wm_class.as_deref() else {
            return Some(exec);
        };
        (same_identity_shape(wm_class, app_id) || same_identity_shape(wm_class, exec))
            .then_some(exec)
    }

    /// Executable identity that may own a window for this entry. A declared
    /// alias target is deliberately excluded: KCM launchers all execute
    /// System Settings, but none of their pins owns the shared host window.
    pub fn match_exec_alias(&self, app_id: &str) -> Option<&str> {
        self.alias_for
            .is_none()
            .then(|| self.launch_exec_alias(app_id))
            .flatten()
    }
}

fn normalized_identity(value: &str) -> String {
    let value = value
        .trim()
        .to_ascii_lowercase()
        .replace(['_', ' '], "-");
    value
        .strip_suffix(".desktop")
        .filter(|value| !value.is_empty())
        .unwrap_or(&value)
        .to_string()
}

fn same_identity_shape(a: &str, b: &str) -> bool {
    let a = normalized_identity(a);
    let b = normalized_identity(b);
    a == b
        || last_identity_segment(&a) == Some(b.as_str())
        || last_identity_segment(&b) == Some(a.as_str())
}

fn last_identity_segment(value: &str) -> Option<&str> {
    value.rsplit_once('.').map(|(_, segment)| segment)
}

pub fn entry_identity(app_id: &str) -> EntryIdentity {
    let Some(entry) = find_desktop(app_id, &[]) else {
        return EntryIdentity::default();
    };
    EntryIdentity {
        wm_class: entry.startup_wm_class().map(str::to_string),
        exec_base: entry.exec().and_then(exec_argv0_base),
        alias_for: entry
            .desktop_entry("X-KDE-AliasFor")
            .map(str::to_string),
    }
}

/// First real token of an Exec line, basename'd. Generic runtime wrappers are
/// dropped — matching windows on them would cross-match unrelated apps.
fn exec_argv0_base(exec: &str) -> Option<String> {
    const GENERIC: &[&str] = &[
        "env", "sh", "bash", "zsh", "flatpak", "snap", "node", "gjs", "ruby", "perl",
    ];
    const GENERIC_FAMILIES: &[&str] = &["electron", "python", "java", "wine"];
    let argv0 = exec
        .split_whitespace()
        .map(|token| token.trim_matches('"'))
        .find(|token| *token != "env" && !token.contains('='))?;
    let base = argv0.rsplit('/').next().unwrap_or(argv0);
    let lower = base.to_ascii_lowercase();
    let generic = GENERIC.contains(&lower.as_str())
        || GENERIC_FAMILIES
            .iter()
            .any(|family| lower.starts_with(family));
    (!base.is_empty() && !generic).then(|| base.to_string())
}

/// The Surfboard app icon from a development tree (target/<profile>/surfboard
/// -> repo/assets), where no hicolor entry is installed.
fn dev_tree_app_icon() -> Option<String> {
    let path = std::env::current_exe()
        .ok()?
        .parent()?
        .parent()?
        .parent()?
        .join("assets/app-icon.png");
    if !path.is_file() {
        return None;
    }
    icon_url(&path).ok()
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

    icon_url(&path).ok()
}

fn override_cache_key(src: &str, value: &str) -> String {
    format!("{src}\0{value}")
}

/// The icon file's `file://` URL, once it is known to be a supported, readable
/// image of at most `MAX_ICON_BYTES`. Its bytes are read only where it is
/// rendered (src/dock_icons.rs), never held here.
fn icon_url(path: &std::path::Path) -> Result<String, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "svg" | "png" | "jpg" | "jpeg" | "webp") {
        return Err("Icon must be SVG, PNG, JPEG, or WebP".to_string());
    }
    let metadata =
        std::fs::metadata(path).map_err(|_| "Icon file could not be read".to_string())?;
    if !metadata.is_file() || std::fs::File::open(path).is_err() {
        return Err("Icon file could not be read".to_string());
    }
    if metadata.len() > MAX_ICON_BYTES {
        return Err("Icon file is larger than 8 MiB".to_string());
    }
    glib::filename_to_uri(path, None)
        .map(|uri| uri.to_string())
        .map_err(|_| "Icon file could not be read".to_string())
}

/// The path behind a `file://` icon URL.
pub(crate) fn file_url_path(url: &str) -> Option<PathBuf> {
    if !url.starts_with("file://") {
        return None;
    }
    glib::filename_from_uri(url).ok().map(|(path, _)| path)
}

pub(crate) fn validate_data_url(value: &str) -> Result<String, String> {
    if value.len() as u64 > MAX_ICON_BYTES * 2 {
        return Err("Icon data URL is too large".to_string());
    }
    const MIMES: [&str; 4] = [
        "data:image/svg+xml",
        "data:image/png",
        "data:image/jpeg",
        "data:image/webp",
    ];
    if !MIMES.iter().any(|mime| value.starts_with(mime)) || !value.contains(',') {
        return Err("Icon data URL must contain an SVG, PNG, JPEG, or WebP image".to_string());
    }
    Ok(value.to_string())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exec_argv0_extraction_skips_env_and_generic_runtimes() {
        assert_eq!(
            exec_argv0_base("youtube-music %U --ozone-platform=wayland"),
            Some("youtube-music".to_string())
        );
        assert_eq!(
            exec_argv0_base("env FOO=bar /opt/Vendor/app --flag"),
            Some("app".to_string())
        );
        // Runtime wrappers would cross-match unrelated apps.
        assert_eq!(exec_argv0_base("/usr/lib/electron39/electron /usr/lib/x/app.asar"), None);
        assert_eq!(exec_argv0_base("flatpak run org.foo.Bar"), None);
        assert_eq!(exec_argv0_base("python3 -m someapp"), None);
        assert_eq!(exec_argv0_base(""), None);
    }

    #[test]
    fn launch_exec_alias_accepts_kcm_hosts_but_rejects_shared_pwa_hosts() {
        let kcm = EntryIdentity {
            wm_class: None,
            exec_base: Some("systemsettings".into()),
            alias_for: Some("systemsettings".into()),
        };
        assert_eq!(kcm.launch_exec_alias("kcm_bluetooth"), Some("systemsettings"));
        assert_eq!(kcm.match_exec_alias("kcm_bluetooth"), None);

        let linear = EntryIdentity {
            wm_class: Some("crx_bgdbmehlmdmddlgneophbcddadgknlpm".into()),
            exec_base: Some("brave".into()),
            alias_for: None,
        };
        assert_eq!(
            linear.launch_exec_alias("brave-bgdbmehlmdmddlgneophbcddadgknlpm-Default"),
            None
        );
    }

    #[test]
    fn data_url_validation_accepts_images_only() {
        assert!(validate_data_url("data:image/png;base64,AA==").is_ok());
        assert!(validate_data_url("data:text/html,<script></script>").is_err());
        assert!(validate_data_url("data:image/png;base64").is_err());
    }

    #[test]
    fn internal_settings_toplevel_has_a_human_name() {
        let mut resolver = Resolver::new();
        let (name, _) = resolver.lookup(SETTINGS_APP_ID);
        assert_eq!(name, "Surfboard Settings");
    }

    #[test]
    fn override_cache_changes_only_after_invalidation() {
        let path = std::env::temp_dir().join(format!(
            "surfboard-icon-{}-{}.svg",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        std::fs::write(&path, b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();

        let mut resolver = Resolver::new();
        let value = path.to_string_lossy();
        let first = resolver.resolve_icon_override("path", &value).unwrap();
        // The file's URL, not its bytes.
        assert!(first.starts_with("file:///"), "{first}");
        assert_eq!(file_url_path(&first).as_deref(), Some(path.as_path()));
        // Gone from disk, the cached answer stands until a reload checks again.
        std::fs::remove_file(&path).unwrap();
        assert_eq!(resolver.resolve_icon_override("path", &value).unwrap(), first);
        resolver.invalidate_icon_override("path", &value);
        assert_eq!(
            resolver.resolve_icon_override("path", &value),
            Err("Icon file could not be read".to_string())
        );
    }

    #[test]
    fn icon_urls_are_checked_but_not_read() {
        let dir = std::env::temp_dir().join(format!("surfboard-icon-url-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let spaced = dir.join("icon 512x512@2x (11).png");
        std::fs::write(&spaced, b"not decoded here").unwrap();
        let url = icon_url(&spaced).unwrap();
        assert!(url.contains("%20"), "{url}");
        assert_eq!(file_url_path(&url).as_deref(), Some(spaced.as_path()));
        assert_eq!(icon_url(&dir.join("a.gif")), Err("Icon must be SVG, PNG, JPEG, or WebP".to_string()));
        assert_eq!(icon_url(&dir.join("missing.png")), Err("Icon file could not be read".to_string()));
        assert_eq!(file_url_path("data:image/png;base64,AA=="), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
