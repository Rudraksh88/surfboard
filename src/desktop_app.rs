//! GIO's `GDesktopAppInfo` lookups the host made, without GIO
//! (docs/gtk-free-host.md): an app by desktop id (`g_desktop_app_info_new`),
//! a launcher file's validity (`…_new_from_filename`), its display name,
//! and the default app for a MIME type (`g_app_info_get_default_for_type`),
//! ported from GLib 2.90 gdesktopappinfo.c.

use std::path::{Path, PathBuf};

use crate::keyfile::{Error, KeyFile};

const GROUP: &str = "Desktop Entry";

pub struct DesktopAppInfo {
    id: String,
    path: PathBuf,
    keyfile: KeyFile,
}

impl DesktopAppInfo {
    /// `g_desktop_app_info_new`: the first data directory whose
    /// `applications/` tree holds `desktop_id` as a valid launcher
    /// (subdirectories prefix the id: `kde/foo.desktop` is `kde-foo.desktop`);
    /// none when that launcher is `Hidden`.
    pub fn new(desktop_id: &str) -> Option<Self> {
        let info = data_dirs().iter().find_map(|dir| {
            let path = app_path(&dir.join("applications"), desktop_id)?;
            Self::load(&path, desktop_id.to_string())
        })?;
        (!info.keyfile.boolean(GROUP, "Hidden").unwrap_or(false)).then_some(info)
    }

    /// `g_desktop_app_info_new_from_filename`.
    pub fn from_filename(path: &Path) -> Option<Self> {
        let id = path.file_name()?.to_string_lossy().into_owned();
        Self::load(path, id)
    }

    /// `g_desktop_app_info_load_from_keyfile`'s checks: a `[Desktop Entry]`
    /// first, `Type=Application`, and `TryExec`'s and `Exec`'s programs
    /// installed (looked up from `Path` when relative).
    fn load(path: &Path, id: String) -> Option<Self> {
        let keyfile = KeyFile::load_from_file(path).ok()?;
        if keyfile.start_group() != Some(GROUP) || keyfile.string(GROUP, "Type").ok().as_deref() != Some("Application") {
            return None;
        }
        let optional = |key: &str| match keyfile.string(GROUP, key) {
            Ok(value) => Some(Some(value)),
            Err(Error::GroupNotFound | Error::KeyNotFound) => Some(None),
            Err(_) => None,
        };
        let working_dir = optional("Path")?;
        let working_dir = working_dir.as_deref().map(Path::new);
        if let Some(try_exec) = optional("TryExec")?.filter(|value| !value.is_empty()) {
            crate::xdg::find_program(&try_exec, working_dir)?;
        }
        if let Some(exec) = optional("Exec")?.filter(|value| !value.is_empty()) {
            let argv = shell_words::split(&exec).ok()?;
            crate::xdg::find_program(argv.first()?, working_dir)?;
        }
        Some(Self { id, path: path.to_path_buf(), keyfile })
    }

    /// `g_app_info_get_id`: the desktop id, `.desktop` included.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// `g_app_info_get_display_name`: `X-GNOME-FullName`, else `Name`, in
    /// the locale's language.
    pub fn display_name(&self) -> Option<String> {
        self.keyfile
            .locale_string(GROUP, "X-GNOME-FullName")
            .or_else(|_| self.keyfile.locale_string(GROUP, "Name"))
            .ok()
    }

    /// A `[Desktop Entry]` string (`g_desktop_app_info_get_string`).
    pub fn string(&self, key: &str) -> Option<String> {
        self.keyfile.string(GROUP, key).ok()
    }

    /// `g_app_info_get_default_for_type(mime, FALSE)`: the first installed
    /// app among the `[Default Applications]` of every `mimeapps.list` (the
    /// desktop's own first), then their `[Added Associations]` less the
    /// removed ones, then the launchers whose `MimeType` lists it.
    pub fn default_for_type(mime: &str) -> Option<Self> {
        let lists = mimeapps_lists();
        let mut candidates: Vec<String> = Vec::new();
        for list in &lists {
            for id in string_list(list, "Default Applications", mime) {
                if !candidates.contains(&id) {
                    candidates.push(id);
                }
            }
        }
        let mut blocked: Vec<String> = Vec::new();
        for list in &lists {
            for id in string_list(list, "Added Associations", mime) {
                if !blocked.contains(&id) && !candidates.contains(&id) {
                    candidates.push(id);
                }
            }
            for id in string_list(list, "Removed Associations", mime) {
                if !blocked.contains(&id) && !candidates.contains(&id) {
                    blocked.push(id);
                }
            }
        }
        if let Some(info) = candidates.iter().find_map(|id| first_app(id)) {
            return Some(info);
        }
        let mut seen = std::collections::HashSet::new();
        for dir in data_dirs() {
            let mut apps = Vec::new();
            scan_apps(&dir.join("applications"), "", &mut apps);
            apps.sort();
            for (id, path) in apps {
                if !seen.insert(id.clone()) || blocked.contains(&id) {
                    continue;
                }
                let Some(info) = Self::load(&path, id) else { continue };
                let types = info.keyfile.string(GROUP, "MimeType").unwrap_or_default();
                if types.split(';').any(|listed| listed == mime) {
                    return Some(info);
                }
            }
        }
        None
    }
}

/// `g_app_info_launch_default_for_uri(uri, NULL)` for a URI that is not a
/// local file: the scheme's default app (`x-scheme-handler/<scheme>`), its
/// `Exec` with the URI in place of its field code, started detached in its
/// `Path`, as GIO starts it (with `GIO_LAUNCHED_DESKTOP_FILE` set).
pub fn launch_default_for_uri(uri: &str) -> Result<(), String> {
    let scheme = uri.split_once(':').map(|(scheme, _)| scheme.to_ascii_lowercase()).ok_or("not a URI")?;
    let app = DesktopAppInfo::default_for_type(&format!("x-scheme-handler/{scheme}"))
        .ok_or_else(|| format!("no default application for {scheme} URIs"))?;
    let argv = app.command_for(uri)?;
    let (program, args) = argv.split_first().ok_or("empty Exec")?;
    let mut command = std::process::Command::new(program);
    command.args(args).env("GIO_LAUNCHED_DESKTOP_FILE", &app.path);
    if let Some(dir) = app.string("Path").filter(|dir| !dir.is_empty()) {
        command.current_dir(dir);
    }
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    // Reaped off-thread, as GIO's spawn never leaves a zombie.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

impl DesktopAppInfo {
    /// `Exec` split as `g_shell_parse_argv` splits it, with its field codes
    /// expanded for one URI (gdesktopappinfo.c `expand_macro`).
    fn command_for(&self, uri: &str) -> Result<Vec<String>, String> {
        let exec = self.string("Exec").ok_or("no Exec")?;
        let words = shell_words::split(&exec).map_err(|error| error.to_string())?;
        let path = crate::uri::filename_from_uri(uri).map(|path| path.to_string_lossy().into_owned());
        let mut argv = Vec::new();
        for word in words {
            match word.as_str() {
                "%u" | "%U" => argv.push(uri.to_string()),
                "%f" | "%F" => argv.push(path.clone().unwrap_or_else(|| uri.to_string())),
                "%i" => {
                    if let Some(icon) = self.string("Icon").filter(|icon| !icon.is_empty()) {
                        argv.extend(["--icon".to_string(), icon]);
                    }
                }
                "%c" => argv.extend(self.keyfile.locale_string(GROUP, "Name").ok()),
                "%k" => argv.push(self.path.to_string_lossy().into_owned()),
                "%d" | "%D" | "%n" | "%N" | "%v" | "%m" => {}
                _ => argv.push(word.replace("%%", "%")),
            }
        }
        Ok(argv)
    }
}

/// `desktop_file_dir_get_app` across the directories, without the hidden
/// check (the default-app lookup has none).
fn first_app(desktop_id: &str) -> Option<DesktopAppInfo> {
    data_dirs().iter().find_map(|dir| {
        let path = app_path(&dir.join("applications"), desktop_id)?;
        DesktopAppInfo::load(&path, desktop_id.to_string())
    })
}

/// `$XDG_DATA_HOME`, then `$XDG_DATA_DIRS`, without repeats.
fn data_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![crate::xdg::user_data_dir()];
    for dir in crate::xdg::system_data_dirs() {
        if !dir.as_os_str().is_empty() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// The file behind a desktop id in one `applications` tree: the id itself,
/// or a subdirectory per `-`-separated prefix (`get_apps_from_dir`).
fn app_path(applications: &Path, desktop_id: &str) -> Option<PathBuf> {
    let direct = applications.join(desktop_id);
    if direct.is_file() && !desktop_id.contains('/') {
        return Some(direct);
    }
    let (prefix, rest) = desktop_id.split_once('-')?;
    let sub = applications.join(prefix);
    if !sub.is_dir() {
        return None;
    }
    app_path(&sub, rest)
}

fn scan_apps(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if name.ends_with(".desktop") {
            out.push((format!("{prefix}{name}"), path));
        } else if path.is_dir() {
            scan_apps(&path, &format!("{prefix}{name}-"), out);
        }
    }
}

/// Every `mimeapps.list` in GLib's order: the user's config directory, the
/// user's data `applications/`, the system config directories, then the
/// system data `applications/`; in each, the current desktops' own lists
/// before the plain one.
fn mimeapps_lists() -> Vec<KeyFile> {
    let desktops: Vec<String> = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .split(':')
        .filter(|desktop| !desktop.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let mut dirs = vec![crate::xdg::user_config_dir(), crate::xdg::user_data_dir().join("applications")];
    dirs.extend(crate::xdg::system_config_dirs());
    dirs.extend(crate::xdg::system_data_dirs().into_iter().map(|dir| dir.join("applications")));
    let mut lists = Vec::new();
    for dir in dirs {
        for desktop in &desktops {
            if let Ok(list) = KeyFile::load_from_file(dir.join(format!("{desktop}-mimeapps.list"))) {
                lists.push(list);
            }
        }
        if let Ok(list) = KeyFile::load_from_file(dir.join("mimeapps.list")) {
            lists.push(list);
        }
    }
    lists
}

/// `g_key_file_get_string_list`: `;`-separated, empty pieces dropped.
fn string_list(file: &KeyFile, group: &str, key: &str) -> Vec<String> {
    file.string(group, key)
        .map(|value| value.split(';').filter(|piece| !piece.is_empty()).map(str::to_string).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_find_files_in_prefixed_subdirectories() {
        let root = std::env::temp_dir().join(format!("surfboard-desktop-app-{}", std::process::id()));
        let apps = root.join("applications");
        std::fs::create_dir_all(apps.join("kde")).unwrap();
        std::fs::write(apps.join("kde/foo.desktop"), "[Desktop Entry]\nType=Application\nName=Foo\nExec=sh\n").unwrap();
        std::fs::write(apps.join("plain.desktop"), "[Desktop Entry]\nType=Application\nName=P\nExec=sh -c x\n").unwrap();
        std::fs::write(apps.join("gone.desktop"), "[Desktop Entry]\nType=Application\nName=G\nExec=not-installed-x\n").unwrap();
        std::fs::write(apps.join("link.desktop"), "[Desktop Entry]\nType=Link\nName=L\nURL=x\n").unwrap();
        std::fs::write(apps.join("late.desktop"), "[Desktop Action a]\nName=A\n[Desktop Entry]\nType=Application\nName=L\nExec=sh\n").unwrap();
        assert_eq!(app_path(&apps, "kde-foo.desktop"), Some(apps.join("kde/foo.desktop")));
        let load = |id: &str| app_path(&apps, id).and_then(|path| DesktopAppInfo::load(&path, id.to_string()));
        assert_eq!(load("kde-foo.desktop").unwrap().display_name().as_deref(), Some("Foo"));
        assert!(load("plain.desktop").is_some());
        assert!(load("gone.desktop").is_none(), "a missing Exec program refuses the launcher");
        assert!(load("link.desktop").is_none());
        assert!(load("late.desktop").is_none(), "[Desktop Entry] must come first");
        assert!(load("nothing.desktop").is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
