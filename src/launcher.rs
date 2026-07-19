//! Launch desktop applications outside the dock's terminal process group.
//!
//! `cargo run` and the dock share the terminal's foreground process group, so
//! ordinary GIO launches would otherwise receive the dock's Ctrl+C. App and URI
//! launches use GIO's manager API with a child setup that gives the actual
//! application its own session (and thus process group, with no controlling
//! terminal). D-Bus desktop actions create no dock child and can stay direct;
//! Exec-based actions use the small `svelte-dock-launcher` companion because
//! GIO exposes no child-setup hook for `launch_action`.

use std::ffi::{c_int, c_void};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{mpsc, OnceLock};

use gtk4::gio;
use gtk4::glib;
use gtk4::glib::translate::*;

const ACTION_HELPER: &str = "svelte-dock-launcher";
pub const DETACHED_ACTION_ARG: &str = "--detached-launch-action";

struct ActionLaunch {
    program: PathBuf,
    args: Vec<String>,
}

static ACTION_WORKER: OnceLock<Option<mpsc::Sender<ActionLaunch>>> = OnceLock::new();

unsafe extern "C" {
    fn setsid() -> c_int;
}

unsafe extern "C" fn isolate_session(_: *mut c_void) {
    // The freshly forked child is never a process-group leader, so setsid always
    // succeeds: new session, new process group, no controlling terminal. That
    // shields the app from the dock terminal's Ctrl+C and hangup, and keeps its
    // stray output off the tty. setsid is async-signal-safe, as required by
    // GSpawnChildSetupFunc.
    let _ = unsafe { setsid() };
}

pub fn launch_app(app_id: &str) {
    let Some((desktop_id, info)) = desktop_info(app_id) else {
        return;
    };
    if let Err(error) = managed_launch(&info, &[]) {
        eprintln!("[launch] {desktop_id}: {error}");
    }
}

pub fn open_uri(app_id: &str, uri: &str) {
    let Some((desktop_id, info)) = desktop_info(app_id) else {
        return;
    };
    if let Err(error) = managed_launch(&info, &[uri]) {
        eprintln!("[launch] {desktop_id} open {uri}: {error}");
    }
}

pub fn launch_action(app_id: &str, action: &str) {
    let Some((desktop_id, info)) = desktop_info(app_id) else {
        return;
    };
    if !info.list_actions().iter().any(|id| id.as_str() == action) {
        eprintln!("[launch] {desktop_id}: no desktop action {action:?}");
        return;
    }

    // A valid DBusActivatable desktop entry sends ActivateAction to the session
    // bus; no process inherits the dock's group. If the bus is unavailable, use
    // the helper so GIO's Exec fallback is isolated as well.
    if uses_dbus_activation(&info) && session_bus_available() {
        info.launch_action(action, None::<&gio::AppLaunchContext>);
        return;
    }
    launch_exec_action(app_id, action);
}

fn desktop_info(app_id: &str) -> Option<(String, gio::DesktopAppInfo)> {
    let desktop_id = format!("{app_id}.desktop");
    match gio::DesktopAppInfo::new(&desktop_id) {
        Some(info) => Some((desktop_id, info)),
        None => {
            eprintln!("[launch] no desktop entry for {app_id}");
            None
        }
    }
}

fn uses_dbus_activation(info: &gio::DesktopAppInfo) -> bool {
    if !info.boolean("DBusActivatable") {
        return false;
    }
    info.filename()
        .and_then(|path| path.file_name()?.to_str().map(str::to_owned))
        .and_then(|name| name.strip_suffix(".desktop").map(str::to_owned))
        .is_some_and(|app_id| gio::dbus_is_name(&app_id) && !app_id.starts_with(':'))
}

fn session_bus_available() -> bool {
    gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>).is_ok()
}

/// Run an action from a short-lived, process-group-isolated launcher process.
/// This is public only for the dock binary's missing-companion fallback.
pub fn run_detached_action(app_id: &str, action: &str) -> bool {
    let Some((desktop_id, info)) = desktop_info(app_id) else {
        return false;
    };
    if !info.list_actions().iter().any(|id| id.as_str() == action) {
        eprintln!("[launch] {desktop_id}: no desktop action {action:?}");
        return false;
    }

    info.launch_action(action, None::<&gio::AppLaunchContext>);
    if let Ok(connection) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) {
        if let Err(error) = connection.flush_sync(None::<&gio::Cancellable>) {
            eprintln!("[launch] could not flush session bus: {error}");
        }
    }
    true
}

/// Launch through the operating-system-oriented GIO entry point. The raw call
/// keeps the child setup a static async-signal-safe function: the safe gtk-rs
/// wrapper boxes a closure, which is unnecessary in this post-fork boundary.
fn managed_launch(info: &gio::DesktopAppInfo, uris: &[&str]) -> Result<(), glib::Error> {
    managed_launch_with_pid(info, uris, None)
}

fn managed_launch_with_pid(
    info: &gio::DesktopAppInfo,
    uris: &[&str],
    pid_out: Option<&mut glib::ffi::GPid>,
) -> Result<(), glib::Error> {
    unsafe extern "C" fn capture_pid(
        _: *mut gio::ffi::GDesktopAppInfo,
        pid: glib::ffi::GPid,
        data: *mut c_void,
    ) {
        unsafe { *(data as *mut glib::ffi::GPid) = pid };
    }

    let (pid_callback, pid_data) = match pid_out {
        Some(pid) => (
            Some(capture_pid as unsafe extern "C" fn(_, _, _)),
            pid as *mut glib::ffi::GPid as *mut c_void,
        ),
        None => (None, std::ptr::null_mut()),
    };
    let mut error = std::ptr::null_mut();
    // SAFETY: GIO borrows `info` and the temporary URI GList only for this
    // synchronous call. The child and PID callbacks use no captured state; the
    // optional PID pointer remains live until GIO invokes it before returning.
    let launched = unsafe {
        gio::ffi::g_desktop_app_info_launch_uris_as_manager(
            info.to_glib_none().0,
            uris.to_glib_none().0,
            std::ptr::null_mut(),
            glib::SpawnFlags::SEARCH_PATH.into_glib(),
            Some(isolate_session),
            std::ptr::null_mut(),
            pid_callback,
            pid_data,
            &mut error,
        )
    };
    if error.is_null() {
        debug_assert_ne!(launched, glib::ffi::GFALSE);
        Ok(())
    } else {
        Err(unsafe { from_glib_full(error) })
    }
}

fn launch_exec_action(app_id: &str, action: &str) {
    let Ok(current_exe) = std::env::current_exe() else {
        eprintln!("[launch] could not locate {ACTION_HELPER}");
        return;
    };

    let helper = current_exe.with_file_name(ACTION_HELPER);
    let request = if helper.is_file() {
        ActionLaunch {
            program: helper,
            args: vec![app_id.to_owned(), action.to_owned()],
        }
    } else {
        eprintln!(
            "[launch] action helper is missing at {helper:?}; using the dock executable fallback"
        );
        ActionLaunch {
            program: current_exe,
            args: vec![
                DETACHED_ACTION_ARG.to_owned(),
                app_id.to_owned(),
                action.to_owned(),
            ],
        }
    };

    let sender = ACTION_WORKER.get_or_init(|| {
        let (sender, receiver) = mpsc::channel::<ActionLaunch>();
        match std::thread::Builder::new()
            .name("desktop-action-launcher".into())
            .spawn(move || {
                for request in receiver {
                    let mut command = Command::new(&request.program);
                    command
                        .args(&request.args)
                        .stdin(Stdio::null())
                        .process_group(0);
                    match command.status() {
                        Ok(status) if status.success() => {}
                        Ok(status) => {
                            eprintln!("[launch] {:?} exited with {status}", request.program)
                        }
                        Err(error) => {
                            eprintln!("[launch] could not start {:?}: {error}", request.program)
                        }
                    }
                }
            }) {
            Ok(_) => Some(sender),
            Err(error) => {
                eprintln!("[launch] could not start desktop action launcher thread: {error}");
                None
            }
        }
    });
    let Some(sender) = sender else {
        return;
    };
    if sender.send(request).is_err() {
        eprintln!("[launch] desktop action launcher thread stopped unexpectedly");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" {
        fn getpgid(pid: c_int) -> c_int;
        fn getsid(pid: c_int) -> c_int;
        fn kill(pid: c_int, signal: c_int) -> c_int;
    }

    #[test]
    fn managed_spawn_gives_the_application_its_own_session() {
        let key_file = glib::KeyFile::new();
        key_file.set_string("Desktop Entry", "Type", "Application");
        key_file.set_string("Desktop Entry", "Name", "Process group probe");
        key_file.set_string("Desktop Entry", "Exec", "/usr/bin/sleep 5");
        let info = gio::DesktopAppInfo::from_keyfile(&key_file).unwrap();
        let mut pid = 0;

        managed_launch_with_pid(&info, &[], Some(&mut pid)).unwrap();
        assert!(pid > 0);
        assert_eq!(unsafe { getpgid(pid) }, pid);
        assert_eq!(unsafe { getsid(pid) }, pid);

        // Exact PID returned by the launch we own; terminate the probe promptly.
        let _ = unsafe { kill(pid, 15) };
    }

    #[test]
    fn only_valid_dbus_activatable_entries_skip_the_action_helper() {
        let key_file = glib::KeyFile::new();
        key_file.set_string("Desktop Entry", "Type", "Application");
        key_file.set_string("Desktop Entry", "Name", "D-Bus probe");
        key_file.set_string("Desktop Entry", "Exec", "/usr/bin/true");
        key_file.set_boolean("Desktop Entry", "DBusActivatable", true);

        // from_keyfile deliberately has no filename/app-id, so GIO would fall
        // back to Exec even though the boolean itself is true.
        let info = gio::DesktopAppInfo::from_keyfile(&key_file).unwrap();
        assert!(!uses_dbus_activation(&info));
    }
}
