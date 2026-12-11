//! Locate Surfboard's companion binaries. In a dev tree every helper is a
//! sibling of the running executable (cargo + build.rs drop them all into
//! target/<profile>/); an installed layout keeps <prefix>/bin clean and puts
//! the helpers in <prefix>/lib/surfboard instead (scripts/install.sh; the
//! Arch package's prefix is /usr, a source install's /usr/local).

use std::path::{Path, PathBuf};

pub const LIBEXEC_DIR: &str = "/usr/lib/surfboard";

/// Resolve a companion binary: sibling first (so a dev tree never silently
/// runs a stale installed helper), then the libexec directory of the prefix
/// the executable was installed under, then the Arch package's.
pub fn helper(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    helper_beside(&exe, name)
}

fn helper_beside(exe: &Path, name: &str) -> Option<PathBuf> {
    let dir = exe.parent()?;
    let mut candidates = vec![dir.join(name)];
    if let Some(prefix) = dir.parent() {
        candidates.push(prefix.join("lib/surfboard").join(name));
    }
    candidates.push(PathBuf::from(LIBEXEC_DIR).join(name));
    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::helper_beside;

    /// A source install under any prefix finds its helpers in
    /// <prefix>/lib/surfboard, and a sibling still wins (dev trees).
    #[test]
    fn helpers_resolve_beside_the_executable_then_under_its_prefix() {
        let root = std::env::temp_dir().join(format!("surfboard-paths-{}", std::process::id()));
        let bin = root.join("bin");
        let libexec = root.join("lib/surfboard");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&libexec).unwrap();
        let exe = bin.join("surfboard");
        std::fs::write(libexec.join("surfboard-menu"), b"").unwrap();
        assert_eq!(helper_beside(&exe, "surfboard-menu"), Some(libexec.join("surfboard-menu")));
        std::fs::write(bin.join("surfboard-menu"), b"").unwrap();
        assert_eq!(helper_beside(&exe, "surfboard-menu"), Some(bin.join("surfboard-menu")));
        assert_eq!(helper_beside(&exe, "surfboard-no-such-helper"), None);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// KWin reads X-KDE-Wayland-Interfaces from the first application entry
    /// whose Exec resolves to a client's executable. Two packaged entries on
    /// one binary let the wrong one decide: the dock lost window management
    /// once when the stacks entry pointed at /usr/bin/surfboard.
    #[test]
    fn packaged_application_entries_never_share_an_executable() {
        let packaging = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging");
        let mut seen = std::collections::HashMap::new();
        for entry in std::fs::read_dir(&packaging).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|ext| ext != "desktop") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let field = |key: &str| {
                text.lines().find_map(|line| line.strip_prefix(key).map(str::to_string))
            };
            if field("Type=").as_deref() != Some("Application") {
                continue; // service menus are not in KWin's lookup
            }
            let exec = field("Exec=").unwrap();
            let program = exec.split_whitespace().next().unwrap().to_string();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            // Identity-only entries (an app id's name and icon, never
            // launched) run `true`, which is no Wayland client.
            if program == "true" {
                assert_eq!(field("NoDisplay=").as_deref(), Some("true"), "{name} must stay hidden");
                continue;
            }
            if let Some(other) = seen.insert(program.clone(), name.clone()) {
                panic!("{name} and {other} both run {program}");
            }
        }
        assert_eq!(seen.get("/usr/bin/surfboard").map(String::as_str), Some("dock.surfboard.app.desktop"));
        let dock = std::fs::read_to_string(packaging.join("dock.surfboard.app.desktop")).unwrap();
        assert!(dock.contains("X-KDE-Wayland-Interfaces=org_kde_plasma_window_management"));
        // The launcher's Surfboard (back after Quit Dock) starts the service,
        // never the host itself.
        assert_eq!(seen.get("systemctl").map(String::as_str), Some("dock.surfboard.start.desktop"));
        let start = std::fs::read_to_string(packaging.join("dock.surfboard.start.desktop")).unwrap();
        assert!(start.lines().any(|line| line == "Exec=systemctl --user start surfboard.service"));
        assert!(!start.contains("NoDisplay=true"));
        // The default Trash pin's launcher stays out of app menus.
        let trash = std::fs::read_to_string(packaging.join("dock.surfboard.trash.desktop")).unwrap();
        assert!(trash.lines().any(|line| line == "NoDisplay=true"));
        assert_eq!(seen.get("kde-open").map(String::as_str), Some("dock.surfboard.trash.desktop"));
    }
}
