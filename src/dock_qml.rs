//! The dock surface's process (docs/qml-dock-port.md): Quickshell on
//! `stacks/ui/dock/shell.qml`, or surfboard-rs with
//! `SURFBOARD_DOCK_FRONTEND=rust` (src/dock_frontend.rs, docs/rust-frontend.md).
//! Both get the same lines (docs/dock-channel.md).
//!
//! JSON lines over stdio. Host → surface: `{"call": entry, "args": [..]}`,
//! plus `"reply": n` for the one call whose result the host reads. Surface →
//! host: `{"msg": {..}}`, the same object the WebKit page posts, or
//! `{"reply": n, "value": bool}`. As the page's guard does before it loads,
//! calls made before the surface says `ready` are dropped; the host resends
//! its state on `ready`. A surface that exits is started again.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use serde_json::Value;

use crate::dock_frontend::DockFrontend;

/// Longest line the surface reads (its HostChannel): setTasks carries every
/// window's task data in one call.
const MAX_LINE: usize = 4 << 20;
/// Restart backoff after the surface exits: doubles per quick exit, capped.
const RESTART_MIN: Duration = Duration::from_millis(250);
const RESTART_MAX: Duration = Duration::from_secs(5);
/// A surface that lived this long resets the backoff.
const STABLE_RUN: Duration = Duration::from_secs(10);

type Reply = Box<dyn FnOnce(bool)>;

#[derive(Clone)]
pub struct QmlDock(Rc<Inner>);

struct Inner {
    frontend: DockFrontend,
    child: RefCell<Option<Child>>,
    stdin: RefCell<Option<ChildStdin>>,
    ready: Cell<bool>,
    generation: Cell<u64>,
    replies: RefCell<HashMap<u64, Reply>>,
    next_reply: Cell<u64>,
    backoff: Cell<Duration>,
    on_message: RefCell<Option<Rc<dyn Fn(&str)>>>,
    icons: crate::dock_icons::DockIcons,
    /// The last start failure the user was told about, until a start works.
    start_error: RefCell<Option<String>>,
}

impl QmlDock {
    pub fn new(frontend: DockFrontend) -> Self {
        Self(Rc::new(Inner {
            frontend,
            child: RefCell::new(None),
            stdin: RefCell::new(None),
            ready: Cell::new(false),
            generation: Cell::new(0),
            replies: RefCell::new(HashMap::new()),
            next_reply: Cell::new(0),
            backoff: Cell::new(RESTART_MIN),
            on_message: RefCell::new(None),
            icons: crate::dock_icons::DockIcons::new(),
            start_error: RefCell::new(None),
        }))
    }

    /// Start the surface; `on_message` gets each message it posts, as the
    /// page's `dock` script-message handler does.
    pub fn start(&self, on_message: Rc<dyn Fn(&str)>) {
        *self.0.on_message.borrow_mut() = Some(on_message);
        self.spawn();
    }

    pub fn call(&self, entry: &str, args: &str) {
        self.send(entry, args, None);
    }

    pub fn call_icons(&self, entry: &str, json: &str) {
        if self.0.ready.get() {
            self.call(entry, &self.0.icons.localize(json));
        }
    }

    pub fn call_bool(&self, entry: &str, args: &str, done: impl FnOnce(bool) + 'static) {
        if !self.0.ready.get() {
            done(false);
            return;
        }
        let id = self.0.next_reply.get() + 1;
        self.0.next_reply.set(id);
        self.0.replies.borrow_mut().insert(id, Box::new(done));
        self.send(entry, args, Some(id));
    }

    /// End the surface; it is started again as after any exit.
    pub fn reload(&self) {
        if let Some(child) = self.0.child.borrow_mut().as_mut() {
            let _ = child.kill();
        }
    }

    fn send(&self, entry: &str, args: &str, reply: Option<u64>) {
        if !self.0.ready.get() {
            return;
        }
        let line = call_line(entry, args, reply);
        let mut stdin = self.0.stdin.borrow_mut();
        let failed = match stdin.as_mut() {
            Some(pipe) => pipe.write_all(line.as_bytes()).and_then(|()| pipe.flush()).is_err(),
            None => false,
        };
        if failed {
            // The reader sees the exit and restarts the surface.
            *stdin = None;
        }
    }

    fn spawn(&self) {
        let generation = self.0.generation.get() + 1;
        self.0.generation.set(generation);
        self.0.ready.set(false);
        self.fail_replies();
        let tag = self.0.frontend.log_tag();
        let child = match command(self.0.frontend).and_then(|mut command| {
            command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|e| e.to_string())
        }) {
            Ok(child) => child,
            Err(error) => {
                eprintln!("[{tag}] could not start the surface: {error}");
                // Without the surface there is no dock to show anything, and
                // the retries below run every few seconds: tell the user once
                // per distinct failure.
                let told = self.0.start_error.borrow().as_deref() == Some(error.as_str());
                if !told {
                    let stop = if error.ends_with('.') { "" } else { "." };
                    crate::notify::background_error(
                        "The dock couldn't start",
                        &format!("{error}{stop} It starts by itself once this is fixed."),
                    );
                    *self.0.start_error.borrow_mut() = Some(error);
                }
                self.restart_later(generation, std::time::Instant::now());
                return;
            }
        };
        *self.0.start_error.borrow_mut() = None;
        let mut child = child;
        let stdout = child.stdout.take();
        *self.0.stdin.borrow_mut() = child.stdin.take();
        *self.0.child.borrow_mut() = Some(child);
        let Some(stdout) = stdout else {
            return;
        };
        let started = std::time::Instant::now();
        let (tx, rx) = async_channel::bounded::<String>(256);
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else {
                    break;
                };
                if tx.send_blocking(line).is_err() {
                    break;
                }
            }
        });
        let weak = Rc::downgrade(&self.0);
        glib::spawn_future_local(async move {
            while let Ok(line) = rx.recv().await {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                if inner.generation.get() != generation {
                    return;
                }
                QmlDock(inner).receive(&line);
            }
            if let Some(inner) = weak.upgrade() {
                if inner.generation.get() == generation {
                    eprintln!("[{tag}] surface exited; restarting");
                    QmlDock(inner).restart_later(generation, started);
                }
            }
        });
    }

    fn receive(&self, line: &str) {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return;
        };
        if let Some(id) = message.get("reply").and_then(Value::as_u64) {
            let value = message.get("value").and_then(Value::as_bool).unwrap_or(false);
            if let Some(done) = self.0.replies.borrow_mut().remove(&id) {
                done(value);
            }
            return;
        }
        let Some(msg) = message.get("msg") else {
            return;
        };
        if msg.get("type").and_then(Value::as_str) == Some("ready") {
            self.0.ready.set(true);
            self.call("setDockAssets", &self.0.icons.assets().to_string());
        }
        let handler = self.0.on_message.borrow().clone();
        if let Some(handler) = handler {
            handler(&msg.to_string());
        }
    }

    fn restart_later(&self, generation: u64, started: std::time::Instant) {
        self.0.ready.set(false);
        self.fail_replies();
        *self.0.stdin.borrow_mut() = None;
        if let Some(mut child) = self.0.child.borrow_mut().take() {
            // Reap off-thread: the surface may still be tearing down.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        let delay = if started.elapsed() >= STABLE_RUN { RESTART_MIN } else { self.0.backoff.get() };
        self.0.backoff.set((delay * 2).min(RESTART_MAX));
        let weak = Rc::downgrade(&self.0);
        glib::timeout_add_local_once(delay, move || {
            if let Some(inner) = weak.upgrade() {
                if inner.generation.get() == generation {
                    QmlDock(inner).spawn();
                }
            }
        });
    }

    fn fail_replies(&self) {
        let pending: Vec<Reply> = self.0.replies.borrow_mut().drain().map(|(_, done)| done).collect();
        for done in pending {
            done(false);
        }
    }
}

/// Quickshell on the dock surface's shell, with the stacks runtime's imports,
/// or surfboard-rs. Either inherits stderr: its lines go where the host's do.
fn command(frontend: DockFrontend) -> Result<std::process::Command, String> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let env = |key: &str| std::env::var_os(key);
    if frontend == DockFrontend::Rust {
        let binary = crate::dock_frontend::rust_binary(&executable, &env)?;
        return Ok(crate::dock_frontend::rust_command(&binary, MAX_LINE));
    }
    let runtime = crate::stack_runtime::resolve(&executable, &env)?;
    crate::stack_runtime::hosted_shell(&runtime, "dock", crate::stack_runtime::DOCK_PROCESS, "surfboard-dock", MAX_LINE)
}

/// One host → surface line. `args` is "" or JSON texts joined by ", ".
fn call_line(entry: &str, args: &str, reply: Option<u64>) -> String {
    let entry = Value::String(entry.to_string());
    match reply {
        Some(id) => format!("{{\"call\":{entry},\"args\":[{args}],\"reply\":{id}}}\n"),
        None => format!("{{\"call\":{entry},\"args\":[{args}]}}\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::call_line;

    #[test]
    fn call_lines_are_json_with_the_page_call_arguments() {
        for (line, entry, args) in [
            (call_line("setTasks", "[{\"a\":1}]", None), "setTasks", serde_json::json!([[{"a": 1}]])),
            (call_line("pointerLeft", "", None), "pointerLeft", serde_json::json!([])),
            (call_line("menuResult", "\"\", \"t1\"", None), "menuResult", serde_json::json!(["", "t1"])),
        ] {
            assert!(line.ends_with('\n'));
            let value: serde_json::Value = serde_json::from_str(line.trim_end()).unwrap();
            assert_eq!(value["call"], entry);
            assert_eq!(value["args"], args);
            assert!(value.get("reply").is_none());
        }
        let value: serde_json::Value =
            serde_json::from_str(call_line("startVisibilityReveal", "3, null, null", Some(7)).trim_end()).unwrap();
        assert_eq!(value["args"], serde_json::json!([3, null, null]));
        assert_eq!(value["reply"], 7);
    }
}
