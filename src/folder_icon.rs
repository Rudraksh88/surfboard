//! What a folder pin shows until the user picks its name and icon: the
//! folder's name, and the icon Dolphin shows for it, picked as KIO's
//! `KFileItem::iconName` picks one: the folder's own `.directory` icon (set in
//! Dolphin's folder properties), else a special folder's icon
//! (`KIOPrivate::iconForStandardPath`), else the theme's `folder`.

use std::path::{Path, PathBuf};

use gtk4::glib;

use crate::apps::Resolver;

/// The folder's name and its icon resolved as the dock draws icons; the
/// theme's plain folder when the picked icon cannot be drawn.
pub fn presentation(resolver: &mut Resolver, folder: &str) -> (String, Option<String>) {
    let path = Path::new(folder);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(folder)
        .to_string();
    let (src, value) = icon_for(path);
    let icon = resolver
        .resolve_icon_override(src, &value)
        .or_else(|_| resolver.resolve_icon_override("theme", "folder"))
        .ok();
    (name, icon)
}

/// The icon as the pin resolver takes one: `("theme", name)` or
/// `("path", file)`.
fn icon_for(folder: &Path) -> (&'static str, String) {
    if let Some(icon) = directory_icon(folder) {
        return icon;
    }
    let icon = standard_icon(folder, &standard_locations()).unwrap_or("folder");
    ("theme", icon.to_string())
}

/// `Icon` from the folder's `.directory`, or `EmptyIcon` while nothing else
/// is in it; `./name` is relative to the folder.
fn directory_icon(folder: &Path) -> Option<(&'static str, String)> {
    // A folder reporting size 0 may be an autofs point not yet mounted:
    // reading inside would mount it (KIO's isDirectoryMounted).
    if std::fs::metadata(folder).ok()?.len() == 0 {
        return None;
    }
    let file = folder.join(".directory");
    if !file.is_file() {
        return None;
    }
    let keyfile = glib::KeyFile::new();
    keyfile
        .load_from_file(&file, glib::KeyFileFlags::NONE)
        .ok()?;
    let read = |key: &str| {
        keyfile
            .string("Desktop Entry", key)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    let mut icon = read("Icon");
    if let Some(empty_icon) = read("EmptyIcon") {
        let empty = std::fs::read_dir(folder)
            .ok()?
            .flatten()
            .all(|entry| entry.file_name() == ".directory");
        if empty {
            icon = Some(empty_icon);
        }
    }
    let icon = icon?;
    if let Some(relative) = icon.strip_prefix("./") {
        return Some(("path", folder.join(relative).to_string_lossy().into_owned()));
    }
    Some(if icon.starts_with('/') {
        ("path", icon)
    } else {
        ("theme", icon)
    })
}

/// KIO's special folders, in its order: a later row wins where paths
/// coincide (home over desktop over documents over the rest). Locations as
/// Qt's QStandardPaths finds them: the XDG user directories, else Qt's
/// defaults in the home folder.
fn standard_locations() -> Vec<(PathBuf, &'static str)> {
    use glib::UserDirectory as Dir;
    let home = glib::home_dir();
    let special =
        |dir: Dir, default: &str| glib::user_special_dir(dir).unwrap_or_else(|| home.join(default));
    vec![
        (special(Dir::Templates, "Templates"), "folder-templates"),
        (special(Dir::PublicShare, "Public"), "folder-public"),
        (special(Dir::Music, "Music"), "folder-music"),
        (special(Dir::Videos, "Videos"), "folder-videos"),
        (special(Dir::Pictures, "Pictures"), "folder-pictures"),
        (std::env::temp_dir(), "folder-temp"),
        (special(Dir::Downloads, "Downloads"), "folder-download"),
        (special(Dir::Documents, "Documents"), "folder-documents"),
        (special(Dir::Desktop, "Desktop"), "user-desktop"),
        (home.clone(), "user-home"),
    ]
}

fn standard_icon(folder: &Path, locations: &[(PathBuf, &'static str)]) -> Option<&'static str> {
    locations
        .iter()
        .rev()
        .find(|(location, _)| location == folder)
        .map(|(_, icon)| *icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folders_own_icon_comes_first() {
        let root =
            std::env::temp_dir().join(format!("surfboard-folder-icon-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(directory_icon(&root), None);
        let write = |text: &str| std::fs::write(root.join(".directory"), text).unwrap();
        write("[Desktop Entry]\nIcon=folder-red\nEmptyIcon=folder-grey\n");
        // Empty but for .directory: the empty icon.
        assert_eq!(directory_icon(&root), Some(("theme", "folder-grey".into())));
        std::fs::write(root.join("file.txt"), "x").unwrap();
        assert_eq!(directory_icon(&root), Some(("theme", "folder-red".into())));
        write("[Desktop Entry]\nIcon=./cover.png\n");
        assert_eq!(
            directory_icon(&root),
            Some((
                "path",
                root.join("cover.png").to_string_lossy().into_owned()
            ))
        );
        write("[Desktop Entry]\nIcon=/opt/icons/box.svg\n");
        assert_eq!(
            directory_icon(&root),
            Some(("path", "/opt/icons/box.svg".into()))
        );
        write("[Other]\nIcon=folder-red\n");
        assert_eq!(directory_icon(&root), None);
        assert_eq!(icon_for(&root), ("theme", "folder".into()));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn special_folders_as_kio_ranks_them() {
        let locations = vec![
            (PathBuf::from("/home/u/Downloads"), "folder-download"),
            (PathBuf::from("/home/u"), "folder-documents"),
            (PathBuf::from("/home/u"), "user-home"),
        ];
        assert_eq!(
            standard_icon(Path::new("/home/u/Downloads"), &locations),
            Some("folder-download")
        );
        // A documents folder set to home reads as home.
        assert_eq!(
            standard_icon(Path::new("/home/u"), &locations),
            Some("user-home")
        );
        assert_eq!(standard_icon(Path::new("/home/u/Other"), &locations), None);
        assert!(standard_locations()
            .iter()
            .any(|(path, icon)| *path == glib::home_dir() && *icon == "user-home"));
    }
}
