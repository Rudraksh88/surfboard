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

    // Export the dock binary's dynamic symbols so its gdk_monitor_get_{width,height}_mm
    // definitions (src/monitor_shim.rs) preempt libgtk's for WebKit's vblank monitor.
    // Scoped to the main bin; the plate/menu helpers don't need it.
    println!("cargo:rustc-link-arg-bin=surfboard=-rdynamic");

    // wayland-client's system backend is needed to wrap GTK's wl_display for
    // plate blur regions. gtk4-layer-shell interposes Wayland symbols and must
    // be loaded first or it cannot assign layer-surface roles.
    println!("cargo:rustc-link-lib=gtk4-layer-shell");

    build_helper("menu", "surfboard-menu");
    build_helper("thumbnailer", "surfboard-thumbnailer");
    build_helper("klauncher", "surfboard-klauncher");
    build_helper("dialog", "surfboard-dialog");
}

/// CMake-build `<subdir>/` and copy its `<bin>` next to the cargo binaries.
fn build_helper(subdir: &str, bin: &str) {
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

    // OUT_DIR = target/<profile>/build/<pkg>-<hash>/out -> target/<profile>.
    let Some(target_dir) = out.ancestors().nth(3).map(Path::to_path_buf) else {
        println!("cargo:warning={bin}: could not locate target dir; helper not copied");
        return;
    };
    // Stage + rename instead of copying onto the destination: a running dock
    // keeps helpers executing from target/, and overwriting a busy binary
    // fails with ETXTBSY while rename just swaps the directory entry.
    let src_bin = build_dir.join(bin);
    let staged = target_dir.join(format!(".{bin}.staged"));
    let dst_bin = target_dir.join(bin);
    let result = std::fs::copy(&src_bin, &staged).and_then(|_| std::fs::rename(&staged, &dst_bin));
    if let Err(e) = result {
        println!("cargo:warning={bin}: install {src_bin:?} -> {dst_bin:?} failed: {e}");
    }
}
