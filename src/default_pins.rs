//! The pins a new install starts with, so the first dock isn't an empty
//! plate: the file manager, web browser and terminal this system already
//! uses, System Settings, Downloads as a stack, then a separator and the
//! Trash. Each only when it is there. They are written once, when no pin file
//! exists yet; after that the file is the user's, even when it lists nothing.

use crate::config::stacks::PinDefaults;
use crate::desktop_app::DesktopAppInfo;
use crate::pins::{self, Pin};

/// Surfboard's own launcher for the Trash (packaging/dock.surfboard.trash.desktop):
/// it opens trash:/ in the file manager, whose tile then shows the window.
const TRASH: &str = "dock.surfboard.trash";
const SYSTEM_SETTINGS: &str = "systemsettings";
const KONSOLE: &str = "org.kde.konsole";

/// The pins to start with: the stored ones, or on a first run the defaults,
/// saved so they are only made once.
pub fn load(defaults: &PinDefaults) -> Vec<Pin> {
    if pins::stored() {
        return pins::load();
    }
    let first = layout(
        &Found {
            file_manager: default_app("inode/directory"),
            browser: default_app("x-scheme-handler/https"),
            terminal: terminal(),
            downloads: downloads(),
        },
        installed,
        defaults,
    );
    pins::save(&first);
    first
}

struct Found {
    file_manager: Option<String>,
    browser: Option<String>,
    terminal: Option<String>,
    downloads: Option<String>,
}

fn layout(found: &Found, installed: impl Fn(&str) -> bool, defaults: &PinDefaults) -> Vec<Pin> {
    let mut apps: Vec<&str> = Vec::new();
    let candidates = [
        found.file_manager.as_deref(),
        found.browser.as_deref(),
        found.terminal.as_deref(),
        Some(SYSTEM_SETTINGS),
    ];
    for id in candidates.into_iter().flatten() {
        if !apps.contains(&id) && installed(id) {
            apps.push(id);
        }
    }
    let mut first: Vec<Pin> = apps.into_iter().map(pins::app_pin).collect();
    if let Some(path) = &found.downloads {
        first.push(crate::pinning::with_defaults(pins::folder_pin(path), defaults));
    }
    if installed(TRASH) {
        first.push(pins::separator_pin());
        first.push(pins::app_pin(TRASH));
    }
    first
}

/// A pin's app id: the desktop id without `.desktop`.
fn default_app(mime: &str) -> Option<String> {
    let app = DesktopAppInfo::default_for_type(mime)?;
    Some(app.id().strip_suffix(".desktop").unwrap_or(app.id()).to_string())
}

fn installed(id: &str) -> bool {
    DesktopAppInfo::new(&format!("{id}.desktop")).is_some()
}

/// Plasma's chosen terminal (System Settings > Default Applications), else
/// Konsole.
fn terminal() -> Option<String> {
    let kdeglobals = crate::xdg::user_config_dir().join("kdeglobals");
    let chosen = crate::keyfile::KeyFile::load_from_file(kdeglobals)
        .ok()
        .and_then(|file| file.string("General", "TerminalService").ok())
        .map(|id| id.strip_suffix(".desktop").unwrap_or(&id).to_string())
        .filter(|id| !id.is_empty());
    Some(chosen.unwrap_or_else(|| KONSOLE.to_string()))
}

fn downloads() -> Option<String> {
    let dir = crate::xdg::user_special_dir(crate::xdg::UserDirectory::Downloads)?;
    let dir = std::fs::canonicalize(dir).ok().filter(|dir| dir.is_dir())?;
    dir.to_str().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Found {
        Found {
            file_manager: Some("org.kde.dolphin".into()),
            browser: Some("firefox".into()),
            terminal: Some(KONSOLE.into()),
            downloads: Some("/home/user/Downloads".into()),
        }
    }

    fn shape(pins: &[Pin]) -> Vec<String> {
        pins.iter()
            .map(|pin| match pin.kind.as_str() {
                "app" => pin.app_id().unwrap_or_default().to_string(),
                "folder" => format!("folder {}", pin.source.path.as_deref().unwrap_or_default()),
                kind => kind.to_string(),
            })
            .collect()
    }

    #[test]
    fn apps_then_downloads_then_the_trash_behind_a_separator() {
        let pins = layout(&found(), |_| true, &PinDefaults::default());
        assert_eq!(
            shape(&pins),
            [
                "org.kde.dolphin",
                "firefox",
                KONSOLE,
                SYSTEM_SETTINGS,
                "folder /home/user/Downloads",
                "separator",
                TRASH
            ]
        );
    }

    #[test]
    fn only_what_is_there_and_each_app_once() {
        let mut found = found();
        found.browser = Some("org.kde.dolphin".into());
        found.downloads = None;
        let pins = layout(&found, |id| id != SYSTEM_SETTINGS && id != TRASH, &PinDefaults::default());
        // No Trash launcher: no separator left dangling at the end.
        assert_eq!(shape(&pins), ["org.kde.dolphin", KONSOLE]);
    }

    #[test]
    fn downloads_opens_as_new_folders_do() {
        let defaults = PinDefaults {
            view: crate::stack_settings::View::Grid,
            ..PinDefaults::default()
        };
        let pins = layout(&found(), |_| true, &defaults);
        let folder = pins.iter().find(|pin| pin.kind == "folder").unwrap();
        assert_eq!(folder.stack.as_ref().map(|stack| stack.view), Some(crate::stack_settings::View::Grid));
    }
}
