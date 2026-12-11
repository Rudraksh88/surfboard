//! The GLib-free lookups (src/xdg.rs, uri.rs, keyfile.rs, desktop_app.rs,
//! mime.rs, mounts.rs) against GLib itself, on this system's real data
//! (docs/gtk-free-host.md). Only the test binary links GLib: the crate still
//! depends on gtk4 for the GTK plate and tooltip helpers. Remove this module
//! together with that dependency.

use std::path::{Path, PathBuf};

use gtk4::gio;
use gtk4::gio::prelude::*;
use gtk4::glib;

const PATHS: &[&str] = &[
    "/home/u/an icon (1)&b=c:d@e+f$g,h;i#j?k%l~m'n!o*p",
    "/tmp/ä ö/x",
    "/a//b/./c/../d/",
    "/",
    "//net/share",
    "/x/[y]{z}|^`\"<>\\",
];

#[test]
fn paths_and_uris_match_glib() {
    for path in PATHS {
        let path = Path::new(path);
        assert_eq!(crate::uri::filename_to_uri(path), glib::filename_to_uri(path, None).ok().map(|u| u.to_string()), "{path:?}");
        let ours = crate::uri::File::for_path(path);
        let theirs = gio::File::for_path(path);
        assert_eq!(ours.uri(), theirs.uri().to_string(), "{path:?}");
        assert_eq!(ours.path(), theirs.path(), "{path:?}");
        assert_eq!(ours.basename(), theirs.basename(), "{path:?}");
    }
    let args = [
        "file:///tmp/a%20b/",
        "file://localhost/x%41",
        "file:///a%2Fb",
        "file:///a#frag",
        "FILE:///Up",
        "smb://nas/Share%20One/x.txt",
        "https://example.com",
        "https://example.com/",
        "https://user@host:8080/p/q.html?x=1#f",
        "trash:/",
        "remote:/",
        "relative/path",
        "./x:y",
        "x:y",
        "mailto:a@b",
        "sftp://h/%zz",
    ];
    for arg in args {
        let ours = crate::uri::File::for_commandline_arg(arg);
        let theirs = gio::File::for_commandline_arg(arg);
        assert_eq!(ours.uri(), theirs.uri().to_string(), "{arg}");
        assert_eq!(ours.path(), theirs.path(), "{arg}");
        assert_eq!(ours.basename(), theirs.basename(), "{arg}");
        assert_eq!(ours.uri_scheme(), theirs.uri_scheme().map(|s| s.to_string()), "{arg}");
        assert_eq!(ours.parse_name(), theirs.parse_name().to_string(), "{arg}");
        let ours = crate::uri::File::for_uri(arg);
        let theirs = gio::File::for_uri(arg);
        assert_eq!(ours.uri(), theirs.uri().to_string(), "{arg}");
        assert_eq!(crate::uri::filename_from_uri(arg), glib::filename_from_uri(arg).ok().map(|(p, _)| p), "{arg}");
    }
}

#[test]
fn directories_and_names_match_glib() {
    use crate::xdg::UserDirectory as Ours;
    use glib::UserDirectory as Theirs;
    assert_eq!(crate::xdg::home_dir(), glib::home_dir());
    assert_eq!(crate::xdg::user_name(), glib::user_name().to_string_lossy());
    assert_eq!(crate::xdg::user_cache_dir(), glib::user_cache_dir());
    assert_eq!(crate::xdg::user_data_dir(), glib::user_data_dir());
    assert_eq!(crate::xdg::user_config_dir(), glib::user_config_dir());
    assert_eq!(crate::xdg::system_data_dirs(), glib::system_data_dirs());
    assert_eq!(crate::xdg::system_config_dirs(), glib::system_config_dirs());
    for (ours, theirs) in [
        (Ours::Desktop, Theirs::Desktop),
        (Ours::Documents, Theirs::Documents),
        (Ours::Downloads, Theirs::Downloads),
        (Ours::Music, Theirs::Music),
        (Ours::Pictures, Theirs::Pictures),
        (Ours::PublicShare, Theirs::PublicShare),
        (Ours::Templates, Theirs::Templates),
        (Ours::Videos, Theirs::Videos),
    ] {
        assert_eq!(crate::xdg::user_special_dir(ours), glib::user_special_dir(theirs), "{ours:?}");
    }
    // GLib never drops repeats and appends "C" even when the locale gave one
    // (LANG=C.UTF-8 yields C.UTF-8, C, C); ours keeps the first of each,
    // which finds the same files.
    let mut names: Vec<String> = Vec::new();
    for name in glib::language_names().iter().map(|n| n.to_string()) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    assert_eq!(crate::xdg::language_names(), names);
    for program in ["sh", "dolphin", "not-a-program-anywhere", "/bin/sh", "/etc", "./x"] {
        assert_eq!(crate::xdg::find_program(program, None), glib::find_program_in_path(program), "{program}");
    }
    let stamp = glib::DateTime::from_unix_local(1_700_000_000).unwrap().format("%Y%m%d-%H%M%S").unwrap();
    assert_eq!(crate::xdg::local_time("%Y%m%d-%H%M%S", Some(1_700_000_000)).unwrap(), stamp.as_str());
}

fn desktop_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in [crate::xdg::user_data_dir().join("applications"), PathBuf::from("/usr/share/applications")] {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        files.extend(entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")));
    }
    files.sort();
    files
}

#[test]
fn key_files_read_as_glib_reads_them() {
    let files = desktop_files();
    if files.len() <= 20 {
        // A package build chroot has only its dependencies' few entries.
        eprintln!("skipped: {} .desktop files here, too few to compare", files.len());
        return;
    }
    for path in files {
        let ours = crate::keyfile::KeyFile::load_from_file(&path);
        let theirs = glib::KeyFile::new();
        let loaded = theirs.load_from_file(&path, glib::KeyFileFlags::NONE).is_ok();
        assert_eq!(ours.is_ok(), loaded, "{path:?}");
        let Ok(ours) = ours else { continue };
        assert_eq!(ours.start_group(), theirs.start_group().as_deref(), "{path:?}");
        for key in ["Name", "Exec", "TryExec", "Type", "Icon", "MimeType", "X-Flatpak", "Path"] {
            let theirs_value = theirs.string("Desktop Entry", key).ok().map(|v| v.to_string());
            assert_eq!(ours.string("Desktop Entry", key).ok(), theirs_value, "{path:?} {key}");
            let theirs_locale = theirs.locale_string("Desktop Entry", key, None).ok().map(|v| v.to_string());
            assert_eq!(ours.locale_string("Desktop Entry", key).ok(), theirs_locale, "{path:?} {key}");
        }
        for key in ["Hidden", "NoDisplay", "DBusActivatable", "Terminal"] {
            assert_eq!(ours.boolean("Desktop Entry", key).ok(), theirs.boolean("Desktop Entry", key).ok(), "{path:?} {key}");
        }
    }
    let config = crate::xdg::user_config_dir().join("kactivitymanagerd-pluginsrc");
    if config.is_file() {
        let theirs = glib::KeyFile::new();
        let loaded = theirs.load_from_file(&config, glib::KeyFileFlags::NONE).is_ok();
        let ours = crate::keyfile::KeyFile::load_from_file(&config);
        assert_eq!(ours.is_ok(), loaded);
        if let Ok(ours) = ours {
            let group = "Plugin-org.kde.ActivityManager.Resources.Scoring";
            assert_eq!(ours.integer(group, "what-to-remember").ok(), theirs.integer(group, "what-to-remember").ok());
        }
    }
}

#[test]
fn apps_resolve_as_gio_resolves_them() {
    for path in desktop_files() {
        let id = path.file_name().unwrap().to_string_lossy().into_owned();
        let ours = crate::desktop_app::DesktopAppInfo::new(&id);
        let theirs = gio::DesktopAppInfo::new(&id);
        assert_eq!(ours.is_some(), theirs.is_some(), "{id}");
        if let (Some(ours), Some(theirs)) = (&ours, &theirs) {
            assert_eq!(ours.display_name(), Some(theirs.display_name().to_string()), "{id}");
            assert_eq!(Some(ours.id().to_string()), theirs.id().map(|i| i.to_string()), "{id}");
            assert_eq!(ours.string("X-Flatpak"), theirs.string("X-Flatpak").map(|s| s.to_string()), "{id}");
        }
        let ours = crate::desktop_app::DesktopAppInfo::from_filename(&path);
        assert_eq!(ours.is_some(), gio::DesktopAppInfo::from_filename(&path).is_some(), "{path:?}");
    }
    for mime in ["inode/directory", "text/plain", "image/png", "application/pdf", "x-scheme-handler/https", "video/mp4"] {
        let ours = crate::desktop_app::DesktopAppInfo::default_for_type(mime).map(|app| app.id().to_string());
        let theirs = gio::AppInfo::default_for_type(mime, false).and_then(|app| app.id()).map(|id| id.to_string());
        assert_eq!(ours, theirs, "{mime}");
    }
}

#[test]
fn content_types_guess_as_gio_guesses_them() {
    let mut names: Vec<String> = [
        "notes.txt", "NOTES.TXT", "x.tar.gz", "Makefile", "makefile", "a.C", "a.c", "README", "README.md",
        "photo.JPG", "song.mp3", "dir/", "noext", ".hidden", "core", "x.desktop", "a.pdf", "b.PDF", "c.docx",
        "archive.tar.zst", "x.rs", "x.qml", "x.py", "CMakeLists.txt", "x.kra", "x.blend1",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for path in desktop_files().iter().take(40) {
        names.push(path.file_name().unwrap().to_string_lossy().into_owned());
    }
    if let Ok(entries) = std::fs::read_dir(crate::xdg::home_dir().join("Downloads")) {
        names.extend(entries.flatten().take(300).map(|e| e.file_name().to_string_lossy().into_owned()));
    }
    for name in names {
        let theirs = gio::content_type_guess(Some(&name), &[]).0.to_string();
        assert_eq!(crate::mime::guess_from_name(Path::new(&name)), theirs, "{name}");
    }
    let types = std::fs::read_to_string("/usr/share/mime/types").unwrap_or_default();
    for mime in types.lines().chain(["application/x-zerosize", "inode/directory", "x/unknown"]) {
        let icon = gio::content_type_get_icon(mime);
        let theirs = icon.downcast_ref::<gio::ThemedIcon>().and_then(|t| t.names().first().map(|n| n.to_string()));
        assert_eq!(Some(crate::mime::icon_name(mime)), theirs, "{mime}");
    }
}

#[test]
fn mounts_list_as_gio_lists_them() {
    let ours: Vec<(String, String, String)> =
        crate::mounts::mounts().into_iter().map(|m| (m.name, m.icon.to_string(), m.uri)).collect();
    let theirs: Vec<(String, String, String)> = gio::VolumeMonitor::get()
        .mounts()
        .into_iter()
        .filter(|m| !m.is_shadowed())
        .map(|m| {
            let icon = m.icon();
            let icon = icon.downcast_ref::<gio::ThemedIcon>().and_then(|t| t.names().first().map(|n| n.to_string()));
            (m.name().to_string(), icon.unwrap_or_default(), m.root().uri().to_string())
        })
        .collect();
    assert_eq!(ours, theirs);
}
