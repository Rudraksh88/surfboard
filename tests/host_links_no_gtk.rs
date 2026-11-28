//! The host binary links no GTK, GLib, GIO, gdk-pixbuf, Pango or cairo, not
//! even indirectly (docs/gtk-free-host.md). The GTK plate and tooltip
//! helpers still do; this checks only `surfboard`.

#[test]
fn the_host_links_no_gtk_stack() {
    let host = env!("CARGO_BIN_EXE_surfboard");
    let output = match std::process::Command::new("ldd").arg(host).output() {
        Ok(output) => output,
        Err(error) => {
            eprintln!("ldd unavailable ({error}); only the direct dependencies are checked");
            let elf = std::fs::read(host).unwrap();
            for name in ["libgtk", "libglib", "libgio", "libgobject", "libpango", "libgdk", "libcairo"] {
                assert!(!elf.windows(name.len()).any(|w| w == name.as_bytes()), "{host} names {name}");
            }
            return;
        }
    };
    let libraries = String::from_utf8_lossy(&output.stdout);
    let banned = ["gtk", "glib", "gio-", "gobject", "gmodule", "pango", "gdk", "pixbuf", "cairo", "graphene", "harfbuzz"];
    let found: Vec<&str> = libraries
        .lines()
        .filter(|line| banned.iter().any(|name| line.split("=>").next().unwrap_or("").contains(name)))
        .collect();
    assert!(found.is_empty(), "{host} links {found:?}");
}
