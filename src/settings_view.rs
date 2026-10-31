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
//! - `{"closing": true}`: the window is closing.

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
}

impl SettingsView {
    /// Start the Settings process at the remembered size. `handler` gets every
    /// event on the main thread, `Closed` last.
    pub fn open(
        width: i32,
        height: i32,
        handler: impl Fn(&SettingsView, Event) + 'static,
    ) -> Option<Self> {
        // This very binary, even once an upgrade or a rebuild has replaced
        // the file it started from (its path then no longer opens), so the
        // window always speaks this host's protocol. The process renames
        // itself from "exe" (settings_window::run).
        let spawned = std::process::Command::new("/proc/self/exe")
            .arg0("surfboard")
            .arg("--settings-surface")
            .arg(width.to_string())
            .arg(height.to_string())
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
    pub fn call(&self, entry: &str, json: &str) {
        let entry = Value::String(entry.to_string());
        self.send(&format!("{{\"call\":{entry},\"args\":[{json}]}}\n"));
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
        if let Some(event) = parse_event(line) {
            self.emit(event);
        }
    }

    fn emit(&self, event: Event) {
        if self.0.closed.get() {
            return;
        }
        if matches!(event, Event::Closed) {
            self.0.closed.set(true);
            // The process exits on its own once its window is gone.
            *self.0.stdin.borrow_mut() = None;
        }
        let handler = self.0.handler.clone();
        handler(self, event);
    }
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
    use super::{parse_event, Event};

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
        assert_eq!(parse_event(r#"{"other":1}"#), None);
    }
}
