//! Hand app, URI, and desktop-action launches to the long-lived
//! `surfboard-klauncher` companion (klauncher/), which launches through
//! KIO so the systemd user manager owns every launched process as a transient
//! `app-….service` in app.slice. Nothing the user launches is ever a child of
//! the dock: a dock crash, restart, or dev-terminal Ctrl+C cannot reach it,
//! and each app gets its own cgroup for OOM/resource accounting.
//!
//! The companion is spawned once at startup ([`warm_up`]) and fed one JSON
//! request per line on stdin; it exits on stdin EOF, so it never outlives the
//! dock. If it dies (or was never started), the next request respawns it.
//!
//! Each request carries an xdg-activation token minted from the dock's own
//! surface at click time, so the launched window is allowed to take focus.

use std::cell::RefCell;
use std::io::Write;
use std::process::{Child, Command, Stdio};

use gtk4::gdk;
use gtk4::gio;
use gtk4::prelude::*;

const COMPANION: &str = "surfboard-klauncher";

thread_local! {
    // All launches originate from bridge command handlers on the GTK main
    // thread, so the companion handle needs no cross-thread sharing.
    static COMPANION_CHILD: RefCell<Option<Child>> = const { RefCell::new(None) };
}

/// Start the companion at dock startup so the first launch pays no spawn cost.
pub fn warm_up() {
    COMPANION_CHILD.with(|cell| {
        ensure_running(&mut cell.borrow_mut());
    });
}

pub fn launch_app(app_id: &str) {
    send(request("launch", app_id, None, None));
}

pub fn open_uri(app_id: &str, uri: &str) {
    send(request("open", app_id, Some(uri), None));
}

/// Folder pins use the configured file manager through the same isolated
/// launcher as app pins, so restarting the dock cannot stop the file manager.
pub fn open_folder(path: &str) {
    let uri = gio::File::for_path(path).uri();
    let app_id = gio::AppInfo::default_for_type("inode/directory", false)
        .and_then(|app| app.id())
        .map(|id| id.strip_suffix(".desktop").unwrap_or(&id).to_owned())
        .filter(|id| !id.is_empty());
    if let Some(app_id) = app_id {
        open_uri(&app_id, &uri);
    } else {
        eprintln!("[launch] No desktop handler for inode/directory; falling back to GIO for {uri}");
        gio::AppInfo::launch_default_for_uri_async(
            &uri,
            None::<&gio::AppLaunchContext>,
            None::<&gio::Cancellable>,
            |result| {
                if let Err(error) = result {
                    eprintln!("[launch] open folder: {error}");
                }
            },
        );
    }
}

pub fn launch_action(app_id: &str, action: &str) {
    send(request("action", app_id, None, Some(action)));
}

fn request(op: &str, app_id: &str, uri: Option<&str>, action: Option<&str>) -> serde_json::Value {
    let mut body = serde_json::json!({ "op": op, "id": app_id });
    if let Some(uri) = uri {
        body["uri"] = uri.into();
    }
    if let Some(action) = action {
        body["action"] = action.into();
    }
    if let Some(token) = mint_activation_token(app_id) {
        body["token"] = token.into();
    }
    body
}

/// Ask the compositor for an xdg-activation token on behalf of the app. GDK
/// binds it to the dock surface's most recent input serial (the click that
/// triggered this launch), so KWin will let the new window take focus instead
/// of applying focus-stealing prevention against a token-less launch.
fn mint_activation_token(app_id: &str) -> Option<String> {
    let display = gdk::Display::default()?;
    let info = gio::DesktopAppInfo::new(&format!("{app_id}.desktop"))?;
    display
        .app_launch_context()
        .startup_notify_id(Some(&info), &[])
        .map(|token| token.to_string())
}

fn send(request: serde_json::Value) {
    COMPANION_CHILD.with(|cell| {
        let mut slot = cell.borrow_mut();
        // A write failure means the companion died since we last checked
        // (killed, crashed): drop the dead handle and retry on a fresh spawn.
        for _ in 0..2 {
            if !ensure_running(&mut slot) {
                return; // spawn failure already reported
            }
            let delivered = slot
                .as_mut()
                .and_then(|child| child.stdin.as_mut())
                .map(|stdin| writeln!(stdin, "{request}").and_then(|_| stdin.flush()).is_ok())
                .unwrap_or(false);
            if delivered {
                return;
            }
            reap(&mut slot);
        }
        eprintln!("[launch] {COMPANION} is unreachable; request dropped: {request}");
    });
}

/// True when a live companion (existing or freshly spawned) holds the slot.
fn ensure_running(slot: &mut Option<Child>) -> bool {
    if let Some(child) = slot.as_mut() {
        match child.try_wait() {
            Ok(None) => return true,
            Ok(Some(status)) => {
                eprintln!("[launch] {COMPANION} exited with {status}; respawning");
                *slot = None;
            }
            Err(error) => {
                eprintln!("[launch] {COMPANION} state check failed: {error}; respawning");
                reap(slot);
            }
        }
    }
    let Some(path) = crate::paths::helper(COMPANION) else {
        eprintln!("[launch] could not locate {COMPANION}");
        return false;
    };
    match Command::new(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
    {
        Ok(child) => {
            *slot = Some(child);
            true
        }
        Err(error) => {
            eprintln!("[launch] spawn {path:?} failed: {error}");
            false
        }
    }
}

fn reap(slot: &mut Option<Child>) {
    if let Some(mut child) = slot.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_carry_only_the_fields_their_op_uses() {
        let launch = request("launch", "org.kde.dolphin", None, None);
        assert_eq!(launch["op"], "launch");
        assert_eq!(launch["id"], "org.kde.dolphin");
        assert!(launch.get("uri").is_none());
        assert!(launch.get("action").is_none());

        let open = request("open", "org.kde.kate", Some("file:///tmp/x"), None);
        assert_eq!(open["uri"], "file:///tmp/x");
        assert!(open.get("action").is_none());

        let action = request("action", "org.kde.konsole", None, Some("NewWindow"));
        assert_eq!(action["action"], "NewWindow");
        assert!(action.get("uri").is_none());
    }
}
