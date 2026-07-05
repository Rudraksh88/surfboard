// Build the native Qt/Kvantum context-menu helper (`svelte-dock-menu`) as part
// of the normal `cargo build`, and drop the binary next to the Rust binaries so
// the host can spawn it as a sibling (same as `svelte-dock-plate`).
//
// It's a separate CMake/Qt subproject because the menu must be real QWidgets to
// pick up the user's QStyle/Kvantum theme, and must position itself with
// LayerShellQt (a C++-only Qt API) to sit above the dock on Wayland. If CMake or
// Qt aren't available the build still succeeds — only the native menu is absent.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let menu_src = manifest.join("menu");
    println!("cargo:rerun-if-changed=menu/main.cpp");
    println!("cargo:rerun-if-changed=menu/CMakeLists.txt");
    println!("cargo:rerun-if-changed=build.rs");

    // Export the dock binary's dynamic symbols so its gdk_monitor_get_{width,height}_mm
    // definitions (src/monitor_shim.rs) preempt libgtk's for WebKit's vblank monitor.
    // Scoped to the main bin; the plate/menu helpers don't need it.
    println!("cargo:rustc-link-arg-bin=svelte-dock=-rdynamic");

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let build_dir = out.join("menu-build");
    let _ = std::fs::create_dir_all(&build_dir);

    let configure = Command::new("cmake")
        .arg("-S")
        .arg(&menu_src)
        .arg("-B")
        .arg(&build_dir)
        .arg("-DCMAKE_BUILD_TYPE=Release")
        .status();
    if !matches!(configure, Ok(s) if s.success()) {
        println!("cargo:warning=svelte-dock-menu: cmake configure failed; native context menu not built");
        return;
    }

    let build = Command::new("cmake")
        .arg("--build")
        .arg(&build_dir)
        .arg("--parallel")
        .status();
    if !matches!(build, Ok(s) if s.success()) {
        println!("cargo:warning=svelte-dock-menu: compile failed; native context menu not built");
        return;
    }

    // OUT_DIR = target/<profile>/build/<pkg>-<hash>/out -> target/<profile>.
    let Some(target_dir) = out.ancestors().nth(3).map(Path::to_path_buf) else {
        println!("cargo:warning=svelte-dock-menu: could not locate target dir; helper not copied");
        return;
    };
    let src_bin = build_dir.join("svelte-dock-menu");
    let dst_bin = target_dir.join("svelte-dock-menu");
    if let Err(e) = std::fs::copy(&src_bin, &dst_bin) {
        println!("cargo:warning=svelte-dock-menu: copy {src_bin:?} -> {dst_bin:?} failed: {e}");
    }
}
