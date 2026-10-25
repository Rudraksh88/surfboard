//! Dock-owned lifetime and request identity for the bounded stacks helper.
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Stdio};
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
    shown: bool,
    closing: bool,
    /// The output's logical centre, which the helper's x is measured from.
    center: f64,
    /// The folder tile's resting centre, relative to the screen centre.
    anchor: f64,
    /// Horizontal span the stack occupies in the dock's tooltip band, in the
    /// same screen-centre frame, so the dock can hide colliding tooltips.
    zone: Option<(f64, f64)>,
}

#[derive(Clone, Copy)]
enum Deadline {
    Open,
    Close,
}

impl Requests {
    fn open(&mut self, pin: &str, center: f64, anchor: f64) -> String {
        self.generation += 1;
        self.pin = Some(pin.into());
        self.held = true;
        self.shown = false;
        self.closing = false;
        self.center = center;
        self.anchor = anchor;
        self.zone = None;
        self.generation.to_string()
    }

    /// The helper reports its zone relative to the anchor it was given.
    fn zone_from(&self, message: &Value) -> Option<(f64, f64)> {
        let zone = message["zone"].as_array()?;
        let (left, right) = (zone.first()?.as_f64()?, zone.get(1)?.as_f64()?);
        (left.is_finite() && right.is_finite() && left <= right)
            .then_some((self.anchor + left, self.anchor + right))
    }

    /// The helper request that points the open stack at its folder tile's
    /// live centre, `offset_x` from the screen centre: only while that folder
    /// is open and not closing, so a late update cannot move a replacement.
    fn arrow(&self, pin: &str, offset_x: f64) -> Option<Value> {
        (self.held && !self.closing && self.pin.as_deref() == Some(pin) && offset_x.is_finite())
            .then(|| json!({"op":"anchor", "token":self.generation.to_string(), "x":self.center + offset_x}))
    }

    fn close(&mut self) -> bool {
        self.pin = None;
        if !self.held || self.closing {
            return false;
        }
        self.closing = true;
        true
    }

    fn waiting_for(&self, generation: u64, deadline: Deadline) -> bool {
        self.generation == generation
            && self.held
            && match deadline {
                Deadline::Open => !self.shown && !self.closing,
                Deadline::Close => self.closing,
            }
    }

    fn report(&mut self, message: &Value) -> bool {
        if message["token"].as_str() != Some(&self.generation.to_string()) {
            return false;
        }
        match message["event"].as_str() {
            Some("opened") if self.held && !self.closing => {
                let zone = self.zone_from(message);
                if zone.is_none() || zone == self.zone {
                    return false;
                }
                self.zone = zone;
            }
            Some("shown") if self.held && !self.closing => {
                self.shown = true;
                self.zone = self.zone_from(message).or(self.zone);
            }
            Some("closing") => {
                self.close();
            }
            Some("closed" | "unavailable") => {
                self.pin = None;
                self.held = false;
                self.shown = false;
                self.closing = false;
                self.zone = None;
            }
            _ => return false,
        }
        true
    }
}

/// The files of a helper's Add to Dock request: a selection's (`uris`), or
/// one launcher's (`uri`, from a helper that predates selections). As many as
/// a Grid shows at most.
fn pin_uris(message: &Value) -> Vec<String> {
    let uris: Vec<String> = match message["uris"].as_array() {
        Some(uris) => uris
            .iter()
            .filter_map(|uri| uri.as_str().map(str::to_string))
            .take(50)
            .collect(),
        None => message["uri"].as_str().map(str::to_string).into_iter().collect(),
    };
    uris.into_iter().filter(|uri| !uri.is_empty()).collect()
}

/// A helper's notification request, bounded: the summary and KIO's reason.
fn notice(message: &Value) -> Option<(String, String)> {
    let summary: String = message["summary"].as_str()?.chars().take(200).collect();
    let body: String = message["body"].as_str()?.chars().take(1000).collect();
    (!summary.trim().is_empty()).then_some((summary, body))
}

#[derive(Clone)]
pub struct Stacks(Rc<Inner>);

struct Inner {
    child: RefCell<Option<Child>>,
    process_generation: Cell<u64>,
    ready: Cell<bool>,
    requests: RefCell<Requests>,
    style: RefCell<crate::stack_style::SentStyle>,
    held: Rc<Cell<bool>>,
    webview: WebView,
    /// Add to Dock on launchers in the stack, with their files' URIs. Not
    /// tied to an opening: the stack closes as the request arrives.
    pin: Box<dyn Fn(&[String])>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(child) = self.child.get_mut().take() {
            reap(child);
        }
    }
}

/// Closing stdin dismisses the surface but lets accepted file jobs, clipboard
/// and drags finish, so the helper is never killed, only waited on off-thread.
fn reap(mut child: Child) {
    child.stdin.take();
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

impl Stacks {
    pub fn new(webview: &WebView, held: Rc<Cell<bool>>, pin: impl Fn(&[String]) + 'static) -> Self {
        Self(Rc::new(Inner {
            child: RefCell::new(None),
            process_generation: Cell::new(0),
            ready: Cell::new(false),
            requests: RefCell::new(Requests::default()),
            style: RefCell::new(Default::default()),
            held,
            webview: webview.clone(),
            pin: Box::new(pin),
        }))
    }

    pub fn toggle_at(
        &self,
        pin: &crate::pins::Pin,
        window: &gtk4::ApplicationWindow,
        offset_x: f64,
        bottom: f64,
        config: &crate::config::Config,
        file_manager: Option<&str>,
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
            monitor.geometry().width() as f64 / 2.0,
            offset_x,
            bottom,
            surface.scale(),
            crate::stack_style::style(config),
            &config.stacks.new_pins,
            file_manager,
        );
    }

    /// `center` is the output's logical centre and `anchor` the folder tile's
    /// resting centre relative to it; the helper places the stack at their sum.
    /// `scale` is the output's fractional scale, which a new stack window only
    /// learns a moment after it maps.
    #[allow(clippy::too_many_arguments)]
    pub fn toggle(
        &self,
        pin: &crate::pins::Pin,
        screen: &str,
        center: f64,
        anchor: f64,
        bottom: i32,
        scale: f64,
        style: Value,
        defaults: &crate::config::stacks::PinDefaults,
        file_manager: Option<&str>,
    ) {
        let x = center + anchor;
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
        if let Err(error) = self.ensure() {
            self.shutdown_with_error(Some(&error));
            return;
        }
        let settings = pin.stack.unwrap_or_default();
        let token = self.0.requests.borrow_mut().open(&pin.id, center, anchor);
        let mut open = json!({"op":"open", "token":token, "folder":folder,
            "screen":screen, "x":x, "bottom":bottom,
            "view":settings.view, "limit":settings.effective_limit(defaults),
            "sort":settings.sort, "reversed":settings.reversed});
        if scale.is_finite() && scale > 0.0 {
            open["scale"] = json!(scale);
        }
        // The Grid's title follows a renamed pin; the Fan's overflow pill
        // names the file manager it opens.
        if let Some(title) = pin
            .name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            open["title"] = json!(title);
        }
        if let Some(name) = file_manager {
            open["file_manager"] = json!(name);
        }
        if let Some(style) = self.0.style.borrow_mut().changed(style) {
            open["style"] = style;
        }
        if !self.write(&open) {
            self.shutdown_with_error(Some(
                "Stacks helper disconnected before the folder could open. Try again.",
            ));
            return;
        }
        self.publish();
        self.arm_deadline(Deadline::Open);
    }

    /// Follow the open folder tile's live (magnified) centre with the stack's
    /// pointer; the body keeps its resting anchor, as menus and the thumbnail
    /// popup do.
    pub fn anchor(&self, pin: &str, offset_x: f64) {
        let request = self.0.requests.borrow().arrow(pin, offset_x);
        if let Some(request) = request {
            let _ = self.write(&request);
        }
    }

    /// Open and not yet closing: the stack still owns the space above the dock.
    pub fn showing(&self) -> bool {
        let requests = self.0.requests.borrow();
        requests.held && !requests.closing
    }

    pub fn close(&self) {
        let started = self.0.requests.borrow_mut().close();
        let token = self.0.requests.borrow().generation.to_string();
        if !self.write(&json!({"op":"close", "token":token})) {
            self.shutdown();
        } else if started {
            self.arm_deadline(Deadline::Close);
        }
    }

    fn arm_deadline(&self, deadline: Deadline) {
        let generation = self.0.requests.borrow().generation;
        let process_generation = self.0.process_generation.get();
        let (seconds, error) = match deadline {
            Deadline::Open => (
                8,
                "Stacks helper did not finish opening within eight seconds. Try again.",
            ),
            Deadline::Close => (
                3,
                "Stacks helper did not finish closing within three seconds. Try again.",
            ),
        };
        let weak = Rc::downgrade(&self.0);
        glib::timeout_add_local_once(std::time::Duration::from_secs(seconds), move || {
            if let Some(inner) = weak.upgrade() {
                if inner.process_generation.get() == process_generation
                    && inner.requests.borrow().waiting_for(generation, deadline)
                {
                    // Drop stdin and release the dock; don't kill accepted file
                    // jobs or a drag. A resumed helper handles EOF and retires.
                    Stacks(inner).shutdown_with_error(Some(error));
                }
            }
        });
    }

    pub fn shutdown(&self) {
        self.shutdown_with_error(None);
    }

    /// Start the helper before the first opening, which then skips its
    /// startup (250 to 400 ms). The dock asks while a folder is pinned.
    pub fn prewarm(&self) {
        if let Err(error) = self.ensure() {
            // The next opening tries again and shows the reason.
            eprintln!("[stacks] could not start the helper ahead of use: {error}");
        }
    }

    /// Stop the helper once no folder is pinned. Without its stdin it closes
    /// an open stack and exits after any drag or file job it still runs.
    pub fn retire(&self) {
        if self.0.child.borrow().is_some() {
            self.shutdown();
        }
    }

    fn shutdown_with_error(&self, error: Option<&str>) {
        if let Some(error) = error {
            eprintln!("[stacks] {error}");
            crate::notify::action_error("Folder stack failed", error);
        }
        self.0
            .process_generation
            .set(self.0.process_generation.get() + 1);
        let child = self.0.child.borrow_mut().take();
        if let Some(child) = child {
            reap(child);
        }
        self.disconnected();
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

    fn publish(&self) {
        let state = self.0.requests.borrow();
        self.0.held.set(state.held);
        let zone = state.zone.map(|(left, right)| [left, right]);
        let event = json!({"open":state.held, "pin":state.pin, "zone":zone});
        self.0.webview.evaluate_javascript(
            &format!("window.__dock?.stackState?.({event});"),
            None,
            None,
            None::<&gio::Cancellable>,
            |_| {},
        );
    }

    fn disconnected(&self) {
        self.0.ready.set(false);
        let generation = self.0.requests.borrow().generation;
        *self.0.requests.borrow_mut() = Requests {
            generation,
            ..Requests::default()
        };
        self.publish();
    }

    fn ensure(&self) -> Result<(), String> {
        if self
            .0
            .child
            .borrow_mut()
            .as_mut()
            .is_some_and(|c| matches!(c.try_wait(), Ok(None)))
        {
            return Ok(());
        }
        let executable = std::env::current_exe().map_err(|e| e.to_string())?;
        let runtime = crate::stack_runtime::resolve(&executable, &|key| std::env::var_os(key))?;
        // A new helper has no style yet; its first opening carries one.
        *self.0.style.borrow_mut() = Default::default();
        let mut child = crate::stack_runtime::command(&runtime, &crate::stack_runtime::Launch::host())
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
                if message["event"] == "pin" {
                    let uris = pin_uris(&message);
                    if !uris.is_empty() {
                        (inner.pin)(&uris);
                    }
                    continue;
                }
                if message["event"] == "notify" {
                    if let Some((summary, body)) = notice(&message) {
                        crate::notify::action_error(&summary, &body);
                    }
                    continue;
                }
                if let Some(launch) = crate::launch_watch::launched(&message) {
                    crate::launch_watch::watch(launch);
                    continue;
                }
                let was_closing = inner.requests.borrow().closing;
                let changed = inner.requests.borrow_mut().report(&message);
                if changed {
                    let stacks = Stacks(inner);
                    // Escape, focus loss and outside presses close inside QML,
                    // without a host close command. Bound that terminal frame too.
                    if !was_closing && stacks.0.requests.borrow().closing {
                        stacks.arm_deadline(Deadline::Close);
                    }
                    stacks.publish();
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
    fn pin_requests_carry_a_selection_or_one_launcher() {
        assert_eq!(
            pin_uris(&json!({"event":"pin", "uris":["file:///a.desktop", "file:///b.desktop"]})),
            vec!["file:///a.desktop".to_string(), "file:///b.desktop".to_string()]
        );
        assert_eq!(
            pin_uris(&json!({"event":"pin", "uri":"file:///a.desktop"})),
            vec!["file:///a.desktop".to_string()]
        );
        assert!(pin_uris(&json!({"event":"pin", "uris":["", 3]})).is_empty());
        assert!(pin_uris(&json!({"event":"pin"})).is_empty());
        let many: Vec<String> = (0..80).map(|i| format!("file:///{i}.desktop")).collect();
        assert_eq!(pin_uris(&json!({"event":"pin", "uris":many})).len(), 50);
    }

    #[test]
    fn helper_notices_are_bounded_and_need_a_summary() {
        assert_eq!(
            notice(
                &json!({"event":"notify", "summary":"Couldn't open Brave", "body":"Could not find the program"})
            ),
            Some((
                "Couldn't open Brave".into(),
                "Could not find the program".into()
            ))
        );
        assert_eq!(
            notice(&json!({"event":"notify", "summary":" ", "body":"x"})),
            None
        );
        assert_eq!(notice(&json!({"event":"notify", "body":"x"})), None);
        let long = notice(&json!({"summary":"s".repeat(500), "body":"b".repeat(5000)})).unwrap();
        assert_eq!((long.0.len(), long.1.len()), (200, 1000));
    }

    #[test]
    fn shown_completes_only_the_current_open_deadline() {
        let mut requests = Requests::default();
        let old = requests.open("folder-a", 960.0, 0.0);
        let old_generation = requests.generation;
        let current = requests.open("folder-b", 960.0, 0.0);
        let generation = requests.generation;
        assert!(!requests.waiting_for(old_generation, Deadline::Open));
        assert!(requests.waiting_for(generation, Deadline::Open));
        assert!(!requests.report(&json!({"event":"shown", "token":old})));
        assert!(!requests.shown);
        assert!(requests.waiting_for(generation, Deadline::Open));
        assert!(requests.report(&json!({"event":"shown", "token":current})));
        assert!(requests.shown);
        assert!(requests.held, "shown keeps the visibility lease until closed");
        assert!(!requests.waiting_for(generation, Deadline::Open));
        assert!(!requests.waiting_for(generation, Deadline::Close));
    }

    #[test]
    fn close_deadline_survives_duplicate_close_and_late_shown_but_not_reopen() {
        let mut requests = Requests::default();
        assert!(!requests.close(), "idle close cannot arm a deadline");
        let token = requests.open("folder-a", 960.0, 0.0);
        let generation = requests.generation;
        assert!(requests.close());
        assert!(!requests.close(), "repeated closes must not restart the clock");
        assert!(!requests.waiting_for(generation, Deadline::Open));
        assert!(requests.waiting_for(generation, Deadline::Close));
        assert!(!requests.report(&json!({"event":"shown", "token":token})));
        assert!(requests.waiting_for(generation, Deadline::Close));
        let replacement = requests.open("folder-a", 960.0, 0.0);
        let next_generation = requests.generation;
        assert!(!requests.shown);
        assert!(!requests.waiting_for(generation, Deadline::Close));
        assert!(!requests.report(&json!({"event":"closed", "token":token})));
        assert!(requests.waiting_for(next_generation, Deadline::Open));
        assert!(requests.report(&json!({"event":"unavailable", "token":replacement})));
        assert!(!requests.held);
        assert!(!requests.waiting_for(next_generation, Deadline::Open));
        assert!(!requests.report(&json!({"event":"shown", "token":replacement})));
    }

    #[test]
    fn helper_initiated_close_waits_for_terminal_frame_only() {
        let mut requests = Requests::default();
        let token = requests.open("folder-a", 960.0, 0.0);
        let generation = requests.generation;
        assert!(requests.report(&json!({"event":"shown", "token":token})));
        assert!(requests.report(&json!({"event":"closing", "token":token})));
        assert!(requests.waiting_for(generation, Deadline::Close));
        assert!(requests.held);
        assert!(requests.pin.is_none());
        assert!(requests.report(&json!({"event":"closed", "token":token})));
        assert!(!requests.waiting_for(generation, Deadline::Close));
        assert!(!requests.held);
    }

    #[test]
    fn zone_is_anchored_refined_by_shown_and_cleared_on_close() {
        let mut requests = Requests::default();
        let old = requests.open("folder-a", 960.0, -120.0);
        let token = requests.open("folder-b", 960.0, 300.0);
        // Stale and malformed reports never set the zone.
        assert!(!requests.report(&json!({"event":"opened", "token":old, "zone":[-10.0, 10.0]})));
        assert!(!requests.report(&json!({"event":"opened", "token":token, "zone":[20.0, -20.0]})));
        assert!(!requests.report(&json!({"event":"opened", "token":token, "zone":"wide"})));
        assert!(requests.zone.is_none());
        // Opening reports the conservative panel; shown refines it to the content.
        assert!(requests.report(&json!({"event":"opened", "token":token, "zone":[-310.0, 110.0]})));
        assert_eq!(requests.zone, Some((-10.0, 410.0)));
        assert!(!requests.report(&json!({"event":"opened", "token":token, "zone":[-310.0, 110.0]})));
        assert!(requests.report(&json!({"event":"shown", "token":token, "zone":[-150.0, 32.0]})));
        assert_eq!(requests.zone, Some((150.0, 332.0)));
        // The stack keeps its space while closing, and releases it once closed.
        assert!(requests.close());
        assert_eq!(requests.zone, Some((150.0, 332.0)));
        assert!(requests.report(&json!({"event":"closed", "token":token})));
        assert!(requests.zone.is_none());
        let reopened = requests.open("folder-b", 960.0, 300.0);
        assert!(requests.zone.is_none(), "a new opening never inherits the old zone");
        assert!(requests.report(&json!({"event":"shown", "token":reopened})));
        assert!(requests.zone.is_none());
    }

    #[test]
    fn arrow_follows_only_the_open_folder_until_it_closes() {
        let mut requests = Requests::default();
        assert!(requests.arrow("folder-a", 10.0).is_none(), "nothing open");
        let old = requests.open("folder-a", 960.0, -120.0);
        let token = requests.open("folder-b", 960.0, 300.0);
        assert_ne!(old, token);
        assert!(requests.arrow("folder-a", -118.0).is_none(), "the replaced folder");
        assert!(requests.arrow("folder-b", f64::NAN).is_none());
        assert_eq!(
            requests.arrow("folder-b", 304.25),
            Some(json!({"op":"anchor", "token":token, "x":1264.25}))
        );
        assert!(requests.close());
        assert!(requests.arrow("folder-b", 300.0).is_none(), "closing keeps its pointer");
    }

    #[test]
    fn stale_close_cannot_release_replacement_or_its_visibility_lease() {
        let mut requests = Requests::default();
        let old = requests.open("folder-a", 960.0, 0.0);
        let new = requests.open("folder-b", 960.0, 0.0);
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
