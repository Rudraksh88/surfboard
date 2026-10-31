//! The dock surface the host talks to (docs/qml-dock-port.md, slice 1).
//!
//! Every host → dock call is `window.__dock.<entry>(args)` in the page's terms:
//! an entry name and its arguments as JSON texts joined by ", ". The WebKit
//! variant evaluates exactly that, behind the same guard the call sites used,
//! so a call made before the page defines the entry is dropped as before. The
//! QML variant sends the same entry and arguments to its process
//! (src/dock_qml.rs).

use gtk4::gio;
use webkit6::prelude::*;
use webkit6::WebView;

#[derive(Clone)]
pub enum DockView {
    Web(WebView),
    Qml(crate::dock_qml::QmlDock),
}

impl DockView {
    /// `window.__dock.<entry>(<args>)`; `args` is "" or JSON texts joined by ", ".
    pub fn call(&self, entry: &str, args: &str) {
        match self {
            Self::Web(webview) => {
                let script = guarded_call(entry, args);
                webview.evaluate_javascript(&script, None, None, None::<&gio::Cancellable>, |_| {});
            }
            Self::Qml(dock) => dock.call(entry, args),
        }
    }

    /// A call whose JSON carries rendered icons (setAppMeta, setPins): the page
    /// takes the data URLs; the QML surface gets cached file URLs instead
    /// (src/dock_icons.rs).
    pub fn call_icons(&self, entry: &str, json: &str) {
        match self {
            Self::Web(_) => self.call(entry, json),
            Self::Qml(dock) => dock.call_icons(entry, json),
        }
    }

    /// The one call whose result the host reads (startVisibilityReveal): `done`
    /// gets the result's truthiness, false when the entry is missing or fails.
    pub fn call_bool(&self, entry: &str, args: &str, done: impl FnOnce(bool) + 'static) {
        match self {
            Self::Web(webview) => {
                let script = format!("Boolean({})", guarded_call(entry, args));
                webview.evaluate_javascript(
                    &script,
                    None,
                    None,
                    None::<&gio::Cancellable>,
                    move |result| done(result.is_ok_and(|value| value.to_boolean())),
                );
            }
            Self::Qml(dock) => dock.call_bool(entry, args, done),
        }
    }

    /// Load the dock surface afresh (the dock menu's Reload Dock UI). It says
    /// `ready` again and the host resends its state.
    pub fn reload(&self) {
        match self {
            Self::Web(webview) => webview.reload(),
            Self::Qml(dock) => dock.reload(),
        }
    }

    /// The page itself, for what only a WebView does (inspector, reload, the
    /// Settings view's related_view).
    pub fn web(&self) -> Option<&WebView> {
        match self {
            Self::Web(webview) => Some(webview),
            Self::Qml(_) => None,
        }
    }
}

fn guarded_call(entry: &str, args: &str) -> String {
    format!("window.__dock && window.__dock.{entry} && window.__dock.{entry}({args})")
}

#[cfg(test)]
mod tests {
    use super::guarded_call;

    #[test]
    fn guarded_call_matches_the_page_guard() {
        assert_eq!(
            guarded_call("setTasks", "[]"),
            "window.__dock && window.__dock.setTasks && window.__dock.setTasks([])"
        );
        assert_eq!(
            guarded_call("pointerLeft", ""),
            "window.__dock && window.__dock.pointerLeft && window.__dock.pointerLeft()"
        );
    }
}
