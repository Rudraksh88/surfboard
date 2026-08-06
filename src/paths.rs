//! Locate Surfboard's companion binaries. In a dev tree every helper is a
//! sibling of the running executable (cargo + build.rs drop them all into
//! target/<profile>/); the packaged layout keeps /usr/bin clean and puts the
//! helpers in the libexec directory instead.

use std::path::PathBuf;

pub const LIBEXEC_DIR: &str = "/usr/lib/surfboard";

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
