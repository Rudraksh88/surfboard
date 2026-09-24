//! Dock-owned lifetime and request identity for the bounded stacks helper.
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use serde_json::{json, Value};
use webkit6::prelude::*;
use webkit6::WebView;

#[derive(Default)]
struct Requests {
    generation: u64,
    pin: Option<String>,
    held: bool,
}

impl Requests {
    fn open(&mut self, pin: &str) -> String {
        self.generation += 1;
        self.pin = Some(pin.into());
        self.held = true;
        self.generation.to_string()
    }

    fn report(&mut self, message: &Value) -> bool {
        if message["token"].as_str() != Some(&self.generation.to_string()) {
            return false;
        }
        match message["event"].as_str() {
            Some("closing") => {
                self.pin = None;
            }
            Some("closed" | "unavailable") => {
                self.pin = None;
                self.held = false;
            }
            _ => return false,
        }
        true
    }
}

#[derive(Clone)]
pub struct Stacks(Rc<Inner>);

struct Inner {
    child: RefCell<Option<Child>>,
    process_generation: Cell<u64>,
    ready: Cell<bool>,
    requests: RefCell<Requests>,
    held: Rc<Cell<bool>>,
    webview: WebView,
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.get_mut().take() {
            // EOF dismisses the surface, but lets accepted jobs/clipboard live.
            child.stdin.take();
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}

impl Stacks {
    pub fn new(webview: &WebView, held: Rc<Cell<bool>>) -> Self {
        Self(Rc::new(Inner {
            child: RefCell::new(None),
            process_generation: Cell::new(0),
            ready: Cell::new(false),
            requests: RefCell::new(Requests::default()),
            held,
            webview: webview.clone(),
        }))
    }

    pub fn toggle_at(
        &self,
        pin: &crate::pins::Pin,
        window: &gtk4::ApplicationWindow,
        offset_x: f64,
        bottom: f64,
        config: &crate::config::Config,
    ) {
        let Some(surface) = window.surface() else {
            return;
        };
        let Some(monitor) = surface.display().monitor_at_surface(&surface) else {
            return;
        };
        let bottom = crate::tooltip_screen_bottom(
            bottom,
            config.layout.floating_margin,
            config.layout.max_zoom,
            config.behavior.tooltip_offset_px,
        );
        self.toggle(
            pin,
            monitor.connector().as_deref().unwrap_or(""),
            monitor.geometry().width() as f64 / 2.0 + offset_x,
            bottom,
            &config.surfaces.tooltip,
        );
    }

    pub fn toggle(
        &self,
        pin: &crate::pins::Pin,
        screen: &str,
        x: f64,
        bottom: i32,
        tooltip: &impl serde::Serialize,
    ) {
        let Some(folder) = pin.folder_path() else {
            return;
        };
        if !x.is_finite() || screen.is_empty() {
            return;
        }
        if self.0.requests.borrow().pin.as_deref() == Some(pin.id.as_str()) {
            self.close();
            return;
        }
        if let Err(error) = self.ensure(tooltip) {
            self.shutdown_with_error(Some(&error));
            return;
        }
        let settings = pin.stack.unwrap_or_default();
        let token = self.0.requests.borrow_mut().open(&pin.id);
        if !self.write(&json!({"op":"open", "token":token, "folder":folder,
            "screen":screen, "x":x, "bottom":bottom,
            "view":settings.view, "limit":settings.effective_limit()}))
        {
            self.shutdown_with_error(Some(
                "Stacks helper disconnected before the folder could open. Try again.",
            ));
            return;
        }
        self.publish(None);
    }

    pub fn close(&self) {
        self.0.requests.borrow_mut().pin = None;
        let token = self.0.requests.borrow().generation.to_string();
        if !self.write(&json!({"op":"close", "token":token})) {
            self.shutdown();
        }
    }

    pub fn shutdown(&self) {
        self.shutdown_with_error(None);
    }

    fn shutdown_with_error(&self, error: Option<&str>) {
        if let Some(error) = error {
            eprintln!("[stacks] {error}");
        }
        self.0
            .process_generation
            .set(self.0.process_generation.get() + 1);
        if let Some(mut child) = self.0.child.borrow_mut().take() {
            child.stdin.take();
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        self.disconnected(error);
    }

    fn write(&self, message: &Value) -> bool {
        self.0
            .child
            .borrow_mut()
            .as_mut()
            .and_then(|child| child.stdin.as_mut())
            .is_some_and(|stdin| {
                writeln!(stdin, "{message}")
                    .and_then(|_| stdin.flush())
                    .is_ok()
            })
    }

    fn publish(&self, error: Option<&str>) {
        let state = self.0.requests.borrow();
        self.0.held.set(state.held);
        let event = json!({"open":state.held, "pin":state.pin, "error":error});
        self.0.webview.evaluate_javascript(
            &format!("window.__dock?.stackState?.({event});"),
            None,
            None,
            None::<&gio::Cancellable>,
            |_| {},
        );
    }

    fn disconnected(&self, error: Option<&str>) {
        self.0.ready.set(false);
        let generation = self.0.requests.borrow().generation;
        *self.0.requests.borrow_mut() = Requests {
            generation,
            ..Requests::default()
        };
        self.publish(error);
    }

    fn ensure(&self, tooltip: &impl serde::Serialize) -> Result<(), String> {
        if self
            .0
            .child
            .borrow_mut()
            .as_mut()
            .is_some_and(|c| matches!(c.try_wait(), Ok(None)))
        {
            return Ok(());
        }
        // This slice runs from a checkout; packaged resource discovery follows
        // with stacks packaging. Never fall back to an unrelated installed UI.
        // Explicit test-only override for startup-failure/recovery checks.
        let launcher = std::env::var_os("SURFBOARD_STACK_TEST_LAUNCHER")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("stacks/launch.py")
            });
        if !launcher.is_file() {
            return Err("Stacks launcher is unavailable".into());
        }
        let mut child = Command::new("python3")
            .arg(launcher)
            .arg("--host")
            .env(
                "SURFBOARD_STACK_TOOLTIP",
                serde_json::to_string(tooltip).unwrap_or_default(),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not start stacks helper: {e}"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or("Stacks output pipe unavailable")?;
        let process_generation = self.0.process_generation.get() + 1;
        self.0.process_generation.set(process_generation);
        self.0.ready.set(false);
        *self.0.child.borrow_mut() = Some(child);
        let (tx, rx) = async_channel::bounded(32);
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else {
                    break;
                };
                if let Ok(message) = serde_json::from_str::<Value>(&line) {
                    if tx.send_blocking(message).is_err() {
                        break;
                    }
                }
            }
        });
        let weak = Rc::downgrade(&self.0);
        glib::spawn_future_local(async move {
            while let Ok(message) = rx.recv().await {
                let Some(inner) = weak.upgrade() else {
                    return;
                };
                if inner.process_generation.get() != process_generation {
                    return;
                }
                if message["event"] == "ready" {
                    inner.ready.set(true);
                }
                let changed = inner.requests.borrow_mut().report(&message);
                if changed {
                    Stacks(inner).publish(None);
                }
            }
            if let Some(inner) = weak.upgrade() {
                if inner.process_generation.get() == process_generation {
                    let error = (!inner.ready.get()).then_some(
                        "Stacks helper exited before it was ready. Check the helper dependencies and try again.",
                    );
                    // Retire this generation so its readiness timer cannot
                    // publish a second error or affect a replacement helper.
                    Stacks(inner).shutdown_with_error(error);
                }
            }
        });
        let weak = Rc::downgrade(&self.0);
        glib::timeout_add_local_once(std::time::Duration::from_secs(5), move || {
            if let Some(inner) = weak.upgrade() {
                if inner.process_generation.get() == process_generation && !inner.ready.get() {
                    Stacks(inner).shutdown_with_error(Some(
                        "Stacks helper did not become ready within five seconds. Try again.",
                    ));
                }
            }
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_close_cannot_release_replacement_or_its_visibility_lease() {
        let mut requests = Requests::default();
        let old = requests.open("folder-a");
        let new = requests.open("folder-b");
        assert!(!requests.report(&json!({"event":"closed", "token":old})));
        assert_eq!(requests.pin.as_deref(), Some("folder-b"));
        assert!(requests.held);
        assert!(requests.report(&json!({"event":"closing", "token":new})));
        assert!(requests.pin.is_none());
        assert!(requests.held, "hold dock through the terminal frame");
        assert!(requests.report(&json!({"event":"closed", "token":new})));
        assert!(!requests.held);
    }
}
