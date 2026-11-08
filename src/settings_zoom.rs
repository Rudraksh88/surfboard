//! macOS-style zoom for the Settings toplevel: ask KWin to toggle vertical
//! maximize while retaining the normal geometry it already owns (a fully
//! maximized window restores instead). Wayland
//! clients cannot move themselves, so the compositor is the only reliable
//! place to implement this operation. The Settings window (its own Quickshell
//! process) asks, and the host does it by that process's pid.

const ZOOM_SCRIPT: &str = r#"
const targetPid = __PID__;
for (const w of workspace.windowList()) {
    if (w.pid !== targetPid) continue;
    if (w.resourceClass !== "surfboard-settings-surface" &&
        w.caption !== "Surfboard Settings") continue;
    const verticallyMaximized = (w.maximizeMode & 1) !== 0;
    const horizontallyMaximized = (w.maximizeMode & 2) !== 0;
    // Fully maximized (Meta+PgUp, Alt+F3, the top edge): the zoom restores,
    // as macOS's green light restores a filled window.
    if (verticallyMaximized && horizontallyMaximized) w.setMaximize(false, false);
    else w.setMaximize(!verticallyMaximized, horizontallyMaximized);
    break;
}
"#;

static ZOOM_WORKER: std::sync::OnceLock<std::sync::mpsc::Sender<u32>> = std::sync::OnceLock::new();

/// Toggle the zoom of the Settings window of process `pid`.
pub fn toggle(pid: u32) {
    let worker = ZOOM_WORKER.get_or_init(|| {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // KWin script names are process-global. One FIFO worker preserves
            // every rapid zoom/restore press without concurrent unload/load
            // races or an unbounded number of short-lived threads.
            while let Ok(pid) = receiver.recv() {
                if let Err(error) = run_zoom_script(pid) {
                    eprintln!("[settings] zoom failed: {error}");
                }
            }
        });
        sender
    });
    if worker.send(pid).is_err() {
        eprintln!("[settings] zoom worker stopped");
    }
}

fn run_zoom_script(pid: u32) -> Result<(), String> {
    use zbus::blocking::{Connection, Proxy};

    let script_name = format!("surfboard-settings-zoom-{pid}");
    let path = std::env::temp_dir().join(format!("{script_name}.js"));
    let source = ZOOM_SCRIPT.replace("__PID__", &pid.to_string());
    std::fs::write(&path, source).map_err(|error| format!("write {}: {error}", path.display()))?;
    let connection = Connection::session().map_err(|error| format!("session bus: {error}"))?;
    let scripting = Proxy::new(
        &connection,
        "org.kde.KWin",
        "/Scripting",
        "org.kde.kwin.Scripting",
    )
    .map_err(|error| format!("scripting proxy: {error}"))?;
    // A stale registration from an interrupted run would fail loadScript.
    let _: Result<bool, _> = scripting.call("unloadScript", &(&script_name,));
    let id: i32 = scripting
        .call(
            "loadScript",
            &(path.to_string_lossy().as_ref(), script_name.as_str()),
        )
        .map_err(|error| format!("loadScript: {error}"))?;
    let script = Proxy::new(
        &connection,
        "org.kde.KWin",
        format!("/Scripting/Script{id}"),
        "org.kde.kwin.Script",
    )
    .map_err(|error| format!("script proxy: {error}"))?;
    script
        .call::<_, _, ()>("run", &())
        .map_err(|error| format!("run: {error}"))?;
    script
        .call::<_, _, ()>("stop", &())
        .map_err(|error| format!("stop: {error}"))?;
    Ok(())
}
