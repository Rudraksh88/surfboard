//! The Settings window the host talks to (docs/qml-dock-port.md, slice 6).
//!
//! Settings runs in its own process, `surfboard --settings-surface`
//! (src/settings_window.rs). That process owns the window and its WebView and
//! exits when Settings closes, so no WebKit process outlives the window. The
//! host keeps every setting's logic. As with the dock (src/dock_view.rs), each
//! host → Settings call is `window.__settings.<entry>(json)` in the page's
//! terms, so a Settings surface written in QML can take the same calls.
//!
//! JSON lines over stdio. Host → window: `{"call": entry, "args": [json]}` and
//! `{"present": true}`. Window → host:
//! - `{"msg": {..}}`: an object the page posts, except the ones the window
//!   acts on itself (close, minimize, zoom and the overlay state);
//! - `{"opened": {"width", "height", "mask"}}`: the size it opened at and
//!   whether its input mask is attached;
//! - `{"size": [w, h]}`: a size the user resized it to, to keep;
//! - `{"zoom": true}`: zoom the window (the QML window asks; the WebKit
//!   process zooms its own);
//! - `{"closing": true}`: the window is closing.
//!
//! The QML Settings (slice 7, `stacks/ui/settings/`) in its own Quickshell
//! process is the default since package release 100;
//! `SURFBOARD_SETTINGS_FRONTEND=webkit` opens the WebKit one until its
//! deletion (release 101).

use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::process::{ChildStdin, Stdio};
use std::rc::Rc;

use gtk4::glib;
use serde_json::Value;

#[derive(Debug, PartialEq)]
pub enum Event {
    /// A page message, as JSON text for `bridge::parse_settings`.
    Message(String),
    Opened { width: i32, height: i32, mask: bool },
    Resized { width: i32, height: i32 },
    /// Sent once: the window closed, or its process ended without saying so.
    Closed,
}

type Handler = Rc<dyn Fn(&SettingsView, Event)>;

#[derive(Clone)]
pub struct SettingsView(Rc<Inner>);

struct Inner {
    stdin: RefCell<Option<ChildStdin>>,
    closed: Cell<bool>,
    handler: Handler,
    pid: u32,
    qml: bool,
    /// The latest catalog sent to the QML window; an older one still being
    /// rendered is dropped when it finishes.
    catalog: Cell<u64>,
    /// Dropping the guard cancels remaining icons on replacement or close.
    catalog_request: RefCell<Option<crate::settings_icons::Request>>,
}

/// Longest line the QML window reads. The application catalog carried every
/// app's icon file as a data URI (several MiB with real icons); its icons now
/// arrive rasterised small (about 6 KiB each), and the limit stays generous.
const MAX_LINE: usize = 64 << 20;

impl SettingsView {
    /// Start the Settings process at the remembered size. `handler` gets every
    /// event on the main thread, `Closed` last.
    pub fn open(
        width: i32,
        height: i32,
        handler: impl Fn(&SettingsView, Event) + 'static,
    ) -> Option<Self> {
        let qml = qml_requested();
        let mut command = if qml {
            match qml_command(width, height) {
                Ok(command) => command,
                Err(error) => {
                    eprintln!("[settings] could not start the QML Settings window: {error}");
                    return None;
                }
            }
        } else {
            // This very binary, even once an upgrade or a rebuild has replaced
            // the file it started from (its path then no longer opens), so the
            // window always speaks this host's protocol. The process renames
            // itself from "exe" (settings_window::run).
            let mut command = std::process::Command::new("/proc/self/exe");
            command
                .arg0("surfboard")
                .arg("--settings-surface")
                .arg(width.to_string())
                .arg(height.to_string());
            command
        };
        let spawned = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string());
        let mut child = match spawned {
            Ok(child) => child,
            Err(error) => {
                eprintln!("[settings] could not start the Settings window: {error}");
                return None;
            }
        };
        let stdout = child.stdout.take()?;
        let view = Self(Rc::new(Inner {
            stdin: RefCell::new(child.stdin.take()),
            closed: Cell::new(false),
            handler: Rc::new(handler),
            pid: child.id(),
            qml,
            catalog: Cell::new(0),
            catalog_request: RefCell::new(None),
        }));
        let (tx, rx) = async_channel::unbounded::<String>();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else {
                    break;
                };
                if tx.send_blocking(line).is_err() {
                    break;
                }
            }
            drop(tx);
            let _ = child.wait();
        });
        let weak = Rc::downgrade(&view.0);
        glib::spawn_future_local(async move {
            while let Ok(line) = rx.recv().await {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                SettingsView(inner).receive(&line);
            }
            if let Some(inner) = weak.upgrade() {
                SettingsView(inner).emit(Event::Closed);
            }
        });
        Some(view)
    }

    /// `window.__settings.<entry>(<json>)`, dropped while the page is loading.
    /// The QML window gets the catalog with its icons rasterised small
    /// (src/settings_icons.rs), rendered off the GTK thread.
    pub fn call(&self, entry: &str, json: &str) {
        if self.0.qml && entry == "applyCatalog" {
            self.send_catalog(json.to_string());
            return;
        }
        self.send_call(entry, json);
    }

    fn send_call(&self, entry: &str, json: &str) {
        let entry = Value::String(entry.to_string());
        self.send(&format!("{{\"call\":{entry},\"args\":[{json}]}}\n"));
    }

    fn send_catalog(&self, json: String) {
        if self.0.closed.get() {
            return;
        }
        let generation = self.0.catalog.get() + 1;
        self.0.catalog.set(generation);
        let (request, rx) = crate::settings_icons::request(json);
        self.0.catalog_request.replace(Some(request));
        let weak = Rc::downgrade(&self.0);
        glib::spawn_future_local(async move {
            let Ok(slim) = rx.recv().await else {
                return;
            };
            if let Some(inner) = weak.upgrade() {
                if inner.catalog.get() == generation && !inner.closed.get() {
                    inner.catalog_request.borrow_mut().take();
                    SettingsView(inner).send_call("applyCatalog", &slim);
                }
            }
        });
    }

    pub fn present(&self) {
        self.send("{\"present\":true}\n");
    }

    fn send(&self, line: &str) {
        let mut stdin = self.0.stdin.borrow_mut();
        let failed = match stdin.as_mut() {
            Some(pipe) => pipe.write_all(line.as_bytes()).and_then(|()| pipe.flush()).is_err(),
            None => false,
        };
        if failed {
            // The reader sees the exit and reports Closed.
            *stdin = None;
        }
    }

    fn receive(&self, line: &str) {
        if is_zoom(line) {
            crate::settings_zoom::toggle(self.0.pid);
        } else if let Some(event) = parse_event(line) {
            self.emit(event);
        }
    }

    fn emit(&self, event: Event) {
        if self.0.closed.get() {
            return;
        }
        if matches!(event, Event::Closed) {
            self.0.closed.set(true);
            self.0.catalog_request.borrow_mut().take();
            // The process exits on its own once its window is gone.
            *self.0.stdin.borrow_mut() = None;
        }
        let handler = self.0.handler.clone();
        handler(self, event);
    }
}

/// Whether Settings opens as the QML window: unless
/// `SURFBOARD_SETTINGS_FRONTEND=webkit` asks for the WebKit one.
pub fn qml_requested() -> bool {
    qml_for(std::env::var("SURFBOARD_SETTINGS_FRONTEND").ok().as_deref())
}

fn qml_for(frontend: Option<&str>) -> bool {
    frontend != Some("webkit")
}

/// Quickshell on the QML Settings shell, opening at `width` x `height`.
fn qml_command(width: i32, height: i32) -> Result<std::process::Command, String> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let runtime = crate::stack_runtime::resolve(&executable, &|key| std::env::var_os(key))?;
    let mut command =
        crate::stack_runtime::hosted_shell(&runtime, "settings", "surfboard-settings-surface", MAX_LINE)?;
    command
        .env("SURFBOARD_SETTINGS_WIDTH", width.to_string())
        .env("SURFBOARD_SETTINGS_HEIGHT", height.to_string())
        // Settings' text is distance-field (stacks/ui/settings/controls/UiText.qml);
        // grayscale like WebKit's on the translucent window, not LCD fringes
        .env("QSG_DISTANCEFIELD_ANTIALIASING", "gray");
    Ok(command)
}

/// The window asking the host to zoom it.
fn is_zoom(line: &str) -> bool {
    serde_json::from_str::<Value>(line).is_ok_and(|message| message.get("zoom").is_some())
}

/// One window → host line as an event; anything else is ignored.
fn parse_event(line: &str) -> Option<Event> {
    let message = serde_json::from_str::<Value>(line).ok()?;
    let size = |value: &Value| {
        let dimension = |key: &str, index: usize| {
            value
                .get(key)
                .or_else(|| value.get(index))
                .and_then(Value::as_i64)
                .map(|n| n as i32)
        };
        Some((dimension("width", 0)?, dimension("height", 1)?))
    };
    if let Some(msg) = message.get("msg") {
        Some(Event::Message(msg.to_string()))
    } else if let Some(opened) = message.get("opened") {
        let (width, height) = size(opened)?;
        let mask = opened.get("mask").and_then(Value::as_bool).unwrap_or(false);
        Some(Event::Opened { width, height, mask })
    } else if let Some((width, height)) = message.get("size").and_then(size) {
        Some(Event::Resized { width, height })
    } else if message.get("closing").is_some() {
        Some(Event::Closed)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_event, qml_for, Event};

    #[test]
    fn qml_is_the_default_and_webkit_is_asked_for() {
        assert!(qml_for(None));
        assert!(qml_for(Some("qml")));
        assert!(qml_for(Some("")));
        assert!(!qml_for(Some("webkit")));
    }

    #[test]
    fn window_lines_become_events() {
        assert_eq!(
            parse_event(r#"{"msg":{"type":"ready"}}"#),
            Some(Event::Message(r#"{"type":"ready"}"#.into()))
        );
        assert_eq!(
            parse_event(r#"{"opened":{"width":898,"height":988,"mask":true}}"#),
            Some(Event::Opened { width: 898, height: 988, mask: true })
        );
        assert_eq!(
            parse_event(r#"{"size":[946,988]}"#),
            Some(Event::Resized { width: 946, height: 988 })
        );
        assert_eq!(parse_event(r#"{"closing":true}"#), Some(Event::Closed));
        assert_eq!(parse_event("not json"), None);
        assert_eq!(parse_event(r#"{"zoom":true}"#), None);
        assert!(super::is_zoom(r#"{"zoom":true}"#));
        assert!(!super::is_zoom(r#"{"msg":{"type":"zoom"}}"#));
        assert_eq!(parse_event(r#"{"other":1}"#), None);
    }
}
