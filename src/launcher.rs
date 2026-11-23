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
//! A launch that fails comes back on the companion's stdout and becomes a
//! notification naming the app; one that started comes back with its PIDs,
//! for [`crate::launch_watch`] to catch an app that quits at once.

use std::cell::RefCell;
use std::io::Write;
use std::process::{Child, Command, Stdio};

use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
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
    if let Some(app_id) = file_manager_id() {
        open_uri(&app_id, &uri);
    } else {
        eprintln!("[launch] No desktop handler for inode/directory; falling back to GIO for {uri}");
        let name = std::path::Path::new(path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string());
        gio::AppInfo::launch_default_for_uri_async(
            &uri,
            None::<&gio::AppLaunchContext>,
            None::<&gio::Cancellable>,
            move |result| {
                if let Err(error) = result {
                    eprintln!("[launch] open folder: {error}");
                    crate::notify::action_error(
                        &format!("Couldn't open {name}"),
                        error.message(),
                    );
                }
            },
        );
    }
}

/// The desktop id of the app folders open with, which Open in File Manager
/// launches.
pub fn file_manager_id() -> Option<String> {
    gio::AppInfo::default_for_type("inode/directory", false)
        .and_then(|app| app.id())
        .map(|id| id.strip_suffix(".desktop").unwrap_or(&id).to_owned())
        .filter(|id| !id.is_empty())
}

/// Names the file manager in a folder menu's Open in File Manager, as the
/// Fan's overflow pill does ("Open in Dolphin"). `name` is asked only when
/// the menu has that item; without a name the generic label stays.
pub fn name_file_manager_in_menu(
    spec: &mut serde_json::Value,
    name: impl FnOnce() -> Option<String>,
) {
    let Some(item) = spec
        .get_mut("items")
        .and_then(serde_json::Value::as_array_mut)
        .and_then(|items| {
            items.iter_mut().find(|item| {
                item.get("id").and_then(serde_json::Value::as_str) == Some("folder:open")
            })
        })
    else {
        return;
    };
    if let Some(name) = name() {
        item["label"] = serde_json::json!(format!("Open in {name}"));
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
        let lost = || {
            let id = request["id"].as_str().unwrap_or_default();
            crate::notify::action_error(
                &format!("Couldn't open {}", app_name(id)),
                &format!("Surfboard's launcher ({COMPANION}) is missing or could not start."),
            );
        };
        // A write failure means the companion died since we last checked
        // (killed, crashed): drop the dead handle and retry on a fresh spawn.
        for _ in 0..2 {
            if !ensure_running(&mut slot) {
                lost(); // the spawn failure is already logged
                return;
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
        lost();
    });
}

/// The app's name as menus show it, for a notification's summary.
fn app_name(app_id: &str) -> String {
    gio::DesktopAppInfo::new(&format!("{app_id}.desktop"))
        .map(|info| info.display_name().to_string())
        .unwrap_or_else(|| app_id.to_string())
}

/// Read the companion's reports of failed and started launches (one JSON
/// line each) and handle them on the main thread.
fn watch_reports(child: &mut Child) {
    let Some(stdout) = child.stdout.take() else {
        return;
    };
    let (tx, rx) = async_channel::unbounded::<String>();
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader};
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if tx.send_blocking(line).is_err() {
                break;
            }
        }
    });
    glib::spawn_future_local(async move {
        while let Ok(line) = rx.recv().await {
            if let Some(failure) = parse_failure(&line) {
                // No process: the dock's launch has ended already.
                crate::launch_watch::launch_ended(&failure.id);
                let name = failure.name.unwrap_or_else(|| app_name(&failure.id));
                crate::notify::action_error(
                    &format!("Couldn't open {name}"),
                    &failure.error,
                );
            } else if let Some(launch) = serde_json::from_str(&line)
                .ok()
                .and_then(|event| crate::launch_watch::launched(&event))
            {
                crate::launch_watch::watch(launch);
            }
        }
    });
}

#[derive(Debug, PartialEq)]
struct Failure {
    id: String,
    /// The app's name from KService, which still has it when GIO refuses an
    /// entry whose program is missing.
    name: Option<String>,
    error: String,
}

fn parse_failure(line: &str) -> Option<Failure> {
    let event: serde_json::Value = serde_json::from_str(line).ok()?;
    if event["event"] != "failed" {
        return None;
    }
    let bounded = |key: &str, limit| {
        event[key]
            .as_str()
            .map(|text| text.chars().take(limit).collect::<String>())
    };
    Some(Failure {
        id: bounded("id", 256)?,
        name: bounded("name", 256).filter(|name| !name.trim().is_empty()),
        error: bounded("error", 1000)?,
    })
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
        .stdout(Stdio::piped())
        .spawn()
    {
        Ok(mut child) => {
            watch_reports(&mut child);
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

    #[test]
    fn folder_menus_name_the_file_manager() {
        let folder_menu = || {
            serde_json::json!({ "kind": "icon", "items": [
                { "type": "header", "label": "Downloads" },
                { "id": "folder:stack", "label": "Open Fan" },
                { "id": "folder:open", "label": "Open in File Manager" },
            ] })
        };
        let mut named = folder_menu();
        name_file_manager_in_menu(&mut named, || Some("Dolphin".into()));
        assert_eq!(named["items"][2]["label"], "Open in Dolphin");
        assert_eq!(named["items"][1]["label"], "Open Fan");

        // No resolvable file manager: the generic label stays.
        let mut unnamed = folder_menu();
        name_file_manager_in_menu(&mut unnamed, || None);
        assert_eq!(unnamed, folder_menu());

        // Other menus never ask for the name.
        let mut app_menu = serde_json::json!({ "kind": "icon", "items": [
            { "id": "newwindow", "label": "New Window" },
        ] });
        let before = app_menu.clone();
        name_file_manager_in_menu(&mut app_menu, || panic!("asked for the name"));
        assert_eq!(app_menu, before);
    }

    #[test]
    fn only_failure_reports_become_notifications() {
        assert_eq!(
            parse_failure(
                r#"{"event":"failed","id":"org.example.App","name":"Example","error":"Could not find the program 'app'"}"#
            ),
            Some(Failure {
                id: "org.example.App".to_string(),
                name: Some("Example".to_string()),
                error: "Could not find the program 'app'".to_string(),
            })
        );
        assert_eq!(
            parse_failure(r#"{"event":"failed","id":"x","error":"gone"}"#).and_then(|f| f.name),
            None
        );
        assert_eq!(
            parse_failure(r#"{"event":"launched","id":"x","name":"X","pids":[42],"error":"y"}"#),
            None
        );
        assert_eq!(parse_failure(r#"{"event":"failed","id":"x"}"#), None);
        assert_eq!(parse_failure("not json"), None);
        let long = format!(
            r#"{{"event":"failed","id":"x","error":"{}"}}"#,
            "e".repeat(5000)
        );
        assert_eq!(parse_failure(&long).unwrap().error.len(), 1000);
    }
}
