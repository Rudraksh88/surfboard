//! Which dock surface the host drives (docs/rust-frontend.md). The QML dock,
//! Quickshell on `stacks/ui/dock/shell.qml`, is the default; with
//! `SURFBOARD_DOCK_FRONTEND=rust` it is surfboard-rs, a Rust frontend that
//! draws the dock, its plate and its tooltip in one process. Both speak the
//! same JSON lines (docs/dock-channel.md) through `DockView`; what differs is
//! the process the host starts, and which native surface helpers start
//! beside it.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The switch, read once at startup.
pub const FRONTEND_ENV: &str = "SURFBOARD_DOCK_FRONTEND";
/// A surfboard-rs binary to run instead of the one found beside the host or
/// on PATH: a path, or a name looked up on PATH.
pub const RS_BIN_ENV: &str = "SURFBOARD_RS_BIN";
pub const RS_BINARY: &str = "surfboard-rs";
/// The native helpers the QML dock needs: the frosted plate and the tooltip.
pub const PLATE: &str = "surfboard-plate";
pub const TOOLTIP: &str = "surfboard-tooltip";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockFrontend {
    Qml,
    Rust,
}

impl DockFrontend {
    /// Exactly `rust` selects surfboard-rs; anything else, or nothing, the
    /// QML dock.
    pub fn from_value(value: Option<&OsStr>) -> Self {
        match value {
            Some(value) if value == "rust" => Self::Rust,
            _ => Self::Qml,
        }
    }

    pub fn from_env() -> Self {
        Self::from_value(std::env::var_os(FRONTEND_ENV).as_deref())
    }

    /// The prefix of the host's log lines about the surface's process.
    pub fn log_tag(self) -> &'static str {
        match self {
            Self::Qml => "dock-qml",
            Self::Rust => "dock-rs",
        }
    }

    /// The native surface helpers the host starts beside this frontend.
    /// surfboard-rs draws its own plate and tooltip, reserves its own
    /// exclusive zone and orders its own surfaces.
    pub fn helpers(self) -> &'static [&'static str] {
        match self {
            Self::Qml => &[PLATE, TOOLTIP],
            Self::Rust => &[],
        }
    }

    pub fn spawns(self, helper: &str) -> bool {
        self.helpers().contains(&helper)
    }
}

/// surfboard-rs for the host running from `executable`: `$SURFBOARD_RS_BIN`
/// when set (an error if it names no executable: a typo must not fall back
/// to another build), else `surfboard-rs` beside the host, else on PATH.
pub fn rust_binary(executable: &Path, env: &dyn Fn(&str) -> Option<OsString>) -> Result<PathBuf, String> {
    let path = env("PATH");
    if let Some(chosen) = env(RS_BIN_ENV).filter(|value| !value.is_empty()) {
        return crate::stack_runtime::which(&chosen, path.as_deref()).ok_or_else(|| {
            format!("{RS_BIN_ENV}={} is not an executable file", Path::new(&chosen).display())
        });
    }
    if let Some(sibling) = executable.parent().map(|dir| dir.join(RS_BINARY)) {
        if crate::stack_runtime::executable(&sibling) {
            return Ok(sibling);
        }
    }
    crate::stack_runtime::which(OsStr::new(RS_BINARY), path.as_deref()).ok_or_else(|| {
        let beside = executable.parent().unwrap_or(executable).display();
        format!("{RS_BINARY} is neither in {beside} nor on PATH (or set {RS_BIN_ENV})")
    })
}

/// The surfboard-rs process. It inherits the host's environment (Wayland,
/// D-Bus, XDG) as the QML dock does; `SURFBOARD_RS_LIVE` lets it on a live
/// session's Wayland socket, and `SURFBOARD_HOST_MAX_LINE` is the longest
/// line the host sends, as the QML dock is told.
pub fn rust_command(binary: &Path, max_line: usize) -> Command {
    let mut command = Command::new(binary);
    command
        .arg("--host")
        .env("SURFBOARD_RS_LIVE", "1")
        .env("SURFBOARD_HOST_MAX_LINE", max_line.to_string());
    command
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn only_rust_selects_the_rust_frontend() {
        assert_eq!(DockFrontend::from_value(Some(OsStr::new("rust"))), DockFrontend::Rust);
        for other in ["", "qml", "web", "Rust", "rust ", "surfboard-rs"] {
            assert_eq!(DockFrontend::from_value(Some(OsStr::new(other))), DockFrontend::Qml, "{other:?}");
        }
        assert_eq!(DockFrontend::from_value(None), DockFrontend::Qml);
    }

    #[test]
    fn the_rust_frontend_starts_no_surface_helpers() {
        assert_eq!(DockFrontend::Qml.helpers(), [PLATE, TOOLTIP]);
        assert!(DockFrontend::Qml.spawns(PLATE) && DockFrontend::Qml.spawns(TOOLTIP));
        assert!(DockFrontend::Rust.helpers().is_empty());
        assert!(!DockFrontend::Rust.spawns(PLATE) && !DockFrontend::Rust.spawns(TOOLTIP));
        assert!(!DockFrontend::Qml.spawns("surfboard-menu"));
    }

    /// A scratch tree: `host/surfboard`, `bin/`, and helpers to place files.
    struct Tree(PathBuf);

    impl Tree {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("surfboard-frontend-test-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("host")).unwrap();
            std::fs::create_dir_all(root.join("bin")).unwrap();
            Self(root)
        }

        fn host(&self) -> PathBuf {
            self.0.join("host/surfboard")
        }

        fn file(&self, relative: &str, mode: u32) -> PathBuf {
            let path = self.0.join(relative);
            std::fs::write(&path, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            path
        }

        fn resolve(&self, extra: &[(&str, &str)]) -> Result<PathBuf, String> {
            let path = self.0.join("bin").into_os_string();
            let env = |key: &str| {
                if key == "PATH" {
                    return Some(path.clone());
                }
                extra.iter().find(|(k, _)| *k == key).map(|(_, v)| OsString::from(v))
            };
            rust_binary(&self.host(), &env)
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_binary_comes_from_the_variable_then_beside_the_host_then_path() {
        let tree = Tree::new("order");
        assert!(tree.resolve(&[]).unwrap_err().contains("surfboard-rs is neither in"));
        let on_path = tree.file("bin/surfboard-rs", 0o755);
        assert_eq!(tree.resolve(&[]).unwrap(), on_path);
        let beside = tree.file("host/surfboard-rs", 0o755);
        assert_eq!(tree.resolve(&[]).unwrap(), beside);
        let chosen = tree.file("chosen", 0o755);
        let chosen_text = chosen.to_str().unwrap();
        assert_eq!(tree.resolve(&[(RS_BIN_ENV, chosen_text)]).unwrap(), chosen);
        // An empty variable is unset.
        assert_eq!(tree.resolve(&[(RS_BIN_ENV, "")]).unwrap(), beside);
    }

    #[test]
    fn a_named_binary_is_looked_up_on_path_and_a_bad_one_never_falls_back() {
        let tree = Tree::new("named");
        tree.file("host/surfboard-rs", 0o755);
        let named = tree.file("bin/surfboard-rs-dev", 0o755);
        assert_eq!(tree.resolve(&[(RS_BIN_ENV, "surfboard-rs-dev")]).unwrap(), named);
        let error = tree.resolve(&[(RS_BIN_ENV, "/nowhere/surfboard-rs")]).unwrap_err();
        assert!(error.contains("SURFBOARD_RS_BIN=/nowhere/surfboard-rs"), "{error}");
        let plain = tree.file("plain", 0o644);
        assert!(tree.resolve(&[(RS_BIN_ENV, plain.to_str().unwrap())]).is_err());
    }

    #[test]
    fn a_file_beside_the_host_must_be_executable() {
        let tree = Tree::new("mode");
        tree.file("host/surfboard-rs", 0o644);
        let on_path = tree.file("bin/surfboard-rs", 0o755);
        assert_eq!(tree.resolve(&[]).unwrap(), on_path);
    }

    #[test]
    fn the_command_runs_hosted_and_live() {
        let command = rust_command(Path::new("/opt/surfboard-rs"), 4 << 20);
        assert_eq!(command.get_program(), "/opt/surfboard-rs");
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["--host"]);
        let envs: Vec<_> = command.get_envs().map(|(k, v)| (k.to_owned(), v.map(OsStr::to_owned))).collect();
        assert!(envs.contains(&("SURFBOARD_RS_LIVE".into(), Some("1".into()))));
        assert!(envs.contains(&("SURFBOARD_HOST_MAX_LINE".into(), Some("4194304".into()))));
        // Nothing else is set or removed: the rest is the host's own.
        assert_eq!(envs.len(), 2);
    }
}
