//! Locate Surfboard's companion binaries. In a dev tree every helper is a
//! sibling of the running executable (cargo + build.rs drop them all into
//! target/<profile>/); the packaged layout keeps /usr/bin clean and puts the
//! helpers in the libexec directory instead.

use std::path::{Path, PathBuf};

pub const LIBEXEC_DIR: &str = "/usr/lib/surfboard";

/// Resolve from the running binary, never from the checkout used to compile it.
/// A development binary must fail locally instead of opening an installed UI.
pub fn stack_launcher() -> Result<PathBuf, String> {
    let launcher = match std::env::var_os("SURFBOARD_STACK_TEST_LAUNCHER") {
        Some(path) => PathBuf::from(path),
        None => stack_launcher_for(&std::env::current_exe().map_err(|e| e.to_string())?),
    };
    if launcher.is_file() {
        Ok(launcher)
    } else {
        Err(format!(
            "Stacks launcher is unavailable: {}",
            launcher.display()
        ))
    }
}

fn stack_launcher_for(executable: &Path) -> PathBuf {
    for ancestor in executable.ancestors().skip(1) {
        if ancestor.file_name().is_some_and(|name| name == "target") {
            if let Some(repo) = ancestor
                .parent()
                .filter(|repo| repo.join("Cargo.toml").is_file())
            {
                return repo.join("stacks/launch.py");
            }
        }
    }
    // /usr/bin/surfboard -> /usr/lib/surfboard/stacks, also usable in DESTDIR
    // staging trees and alternate installation prefixes.
    executable
        .parent()
        .and_then(Path::parent)
        .unwrap_or(Path::new("/usr"))
        .join("lib/surfboard/stacks/launch.py")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_stack_paths_follow_the_binary_prefix() {
        assert_eq!(
            stack_launcher_for(Path::new("/usr/bin/surfboard")),
            Path::new("/usr/lib/surfboard/stacks/launch.py")
        );
        assert_eq!(
            stack_launcher_for(Path::new("/tmp/stage/usr/bin/surfboard")),
            Path::new("/tmp/stage/usr/lib/surfboard/stacks/launch.py")
        );
    }

    #[test]
    fn development_binaries_use_their_own_checkout_launcher() {
        let root = std::env::temp_dir().join(format!("surfboard-paths-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("Cargo.toml"), "").unwrap();
        for binary in [
            "target/debug/surfboard",
            "target/release/surfboard",
            "target/x86_64-unknown-linux-gnu/release/surfboard",
        ] {
            assert_eq!(
                stack_launcher_for(&root.join(binary)),
                root.join("stacks/launch.py")
            );
        }
        // A staged package inside the checkout still selects its own bundle.
        assert_eq!(
            stack_launcher_for(&root.join("packaging/pkg/usr/bin/surfboard")),
            root.join("packaging/pkg/usr/lib/surfboard/stacks/launch.py")
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// Resolve a companion binary: sibling first (so a dev tree never silently
/// runs a stale installed helper), then the packaged libexec directory.
pub fn helper(name: &str) -> Option<PathBuf> {
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)));
    if let Some(path) = sibling {
        if path.is_file() {
            return Some(path);
        }
    }
    let packaged = PathBuf::from(LIBEXEC_DIR).join(name);
    packaged.is_file().then_some(packaged)
}
