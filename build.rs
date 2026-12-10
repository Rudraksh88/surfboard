// Build the native Qt helpers as part of the normal `cargo build`, and drop
// each binary next to the Rust binaries so the host can spawn them as siblings
// (same as `surfboard-plate`):
//   - `surfboard-menu` (menu/): right-click context menu. Real QWidgets to
//     pick up the user's QStyle/Kvantum theme.
//   - `surfboard-thumbnailer` (thumbnailer/): task thumbnail hover popup.
//     QML/QQuickView because KPipeWire's PipeWireSourceItem is a QQuickItem.
// Both must position themselves with LayerShellQt (a C++-only Qt API) to sit
// above the dock on Wayland. If CMake or Qt aren't available the build still
// succeeds — only the native helpers are absent.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    // The GTK plate and tooltip helpers link gtk4-layer-shell first
    // themselves (src/bin/surfboard-plate.rs, surfboard-tooltip.rs); the host
    // links no GTK (docs/gtk-free-host.md).

    build_helper("menu", &["surfboard-menu"]);
    // The popup and the menu compile in the stacks' tooltip painter
    // (thumbnailer/CMakeLists.txt, menu/CMakeLists.txt).
    for shared in ["tooltippaint.h", "tooltippaint.cpp", "tooltipsurface.h", "tooltipsurface.cpp"] {
        println!("cargo:rerun-if-changed=stacks/native/{shared}");
    }
    build_helper("thumbnailer", &["surfboard-thumbnailer"]);
    build_helper("klauncher", &["surfboard-klauncher"]);
    // The dialog card and its full-screen dim are two executables of one
    // CMake project: the card starts the dim from its own directory.
    build_helper("dialog", &["surfboard-dialog", "surfboard-dialog-dim"]);
}

/// CMake-build `<subdir>/` and copy its executables (`bins`) next to the
/// cargo binaries. The first one names the helper in build warnings.
fn build_helper(subdir: &str, bins: &[&str]) {
    let bin = bins[0];
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let src = manifest.join(subdir);
    println!("cargo:rerun-if-changed={subdir}");

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let build_dir = out.join(format!("{subdir}-build"));
    let _ = std::fs::create_dir_all(&build_dir);

    let configure = Command::new("cmake")
        .arg("-S")
        .arg(&src)
        .arg("-B")
        .arg(&build_dir)
        .arg("-DCMAKE_BUILD_TYPE=Release")
        .status();
    if !matches!(configure, Ok(s) if s.success()) {
        println!("cargo:warning={bin}: cmake configure failed; helper not built");
        return;
    }

    let build = Command::new("cmake")
        .arg("--build")
        .arg(&build_dir)
        .arg("--parallel")
        .status();
    if !matches!(build, Ok(s) if s.success()) {
        println!("cargo:warning={bin}: compile failed; helper not built");
        return;
    }

    // OUT_DIR is target/<profile>/build/<pkg>-<hash>/out, and from Cargo
    // 1.100 target/<profile>/build/<pkg>/<hash>/out: the binaries go to the
    // parent of the nearest `build`, target/<profile>.
    let Some(target_dir) = profile_dir(&out) else {
        println!("cargo:warning={bin}: could not locate target dir; helper not copied");
        return;
    };
    // Stage + rename instead of copying onto the destination: a running dock
    // keeps helpers executing from target/, and overwriting a busy binary
    // fails with ETXTBSY while rename just swaps the directory entry.
    for name in bins {
        let src_bin = build_dir.join(name);
        let staged = target_dir.join(format!(".{name}.staged"));
        let dst_bin = target_dir.join(name);
        let result = std::fs::copy(&src_bin, &staged).and_then(|_| std::fs::rename(&staged, &dst_bin));
        if let Err(e) = result {
            println!("cargo:warning={name}: install {src_bin:?} -> {dst_bin:?} failed: {e}");
        }
    }
}

/// target/<profile> for a build script's OUT_DIR, in Cargo's old layout and
/// its 1.100 one (a fixed number of levels up broke with the latter: the
/// helpers landed in target/<profile>/build, and nothing said so).
fn profile_dir(out: &Path) -> Option<PathBuf> {
    out.ancestors()
        .skip(1)
        .find(|dir| dir.file_name().is_some_and(|name| name == "build"))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}
