//! Desktop notifications through the freedesktop service, as `notify-send`
//! posts them: every message from the dock and its helpers that the user
//! should see (docs/dock-notifications.md). Each failure posts its own
//! notification: replacing one still on screen shows nothing new, so a repeat
//! would look like a silent failure. Main thread only.

use std::collections::HashMap;

use gtk4::gio;
use gtk4::glib::{self, variant::ToVariant};

/// A failure of something the user just did: it pops up and is not kept in
/// the history, since they are looking at the dock.
pub fn action_error(summary: &str, body: &str) {
    post(summary, body, true);
}

/// A failure the user may not see happen (the dock started without its pins,
/// a feature switched off): kept in the history.
pub fn background_error(summary: &str, body: &str) {
    post(summary, body, false);
}

fn post(summary: &str, body: &str, transient: bool) {
    let connection = match gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
        Ok(connection) => connection,
        Err(error) => {
            eprintln!("[notify] no session bus: {error}");
            return;
        }
    };
    connection.call(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "Notify",
        Some(&parameters(summary, body, transient)),
        Some(glib::VariantTy::new("(u)").unwrap()),
        gio::DBusCallFlags::NONE,
        -1,
        gio::Cancellable::NONE,
        |result| {
            if let Err(error) = result {
                eprintln!("[notify] {error}");
            }
        },
    );
}

/// Posted as Surfboard: its desktop entry gives Plasma the name, the icon and
/// the per-app notification settings. Bodies are plain text (KIO's errors,
/// file names, an app's output); Plasma reads them as markup, so they are
/// escaped.
fn parameters(summary: &str, body: &str, transient: bool) -> glib::Variant {
    let mut hints = HashMap::from([("desktop-entry".to_string(), "dock.surfboard.app".to_variant())]);
    if transient {
        hints.insert("transient".to_string(), true.to_variant());
    }
    (
        "Surfboard",
        0u32,
        "surfboard",
        summary,
        escape_markup(body),
        Vec::<String>::new(),
        hints,
        -1i32,
    )
        .to_variant()
}

fn escape_markup(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notify_parameters_match_the_freedesktop_signature() {
        let action = parameters("Summary", "Body", true);
        assert_eq!(action.type_().as_str(), "(susssasa{sv}i)");
        // Never replacing one: each failure pops up.
        assert_eq!(action.child_value(1).get::<u32>(), Some(0));
        let hints = |parameters: &glib::Variant| {
            parameters
                .child_value(6)
                .get::<HashMap<String, glib::Variant>>()
                .unwrap()
        };
        let action = hints(&action);
        assert_eq!(
            action["desktop-entry"].get::<String>(),
            Some("dock.surfboard.app".to_string())
        );
        assert_eq!(action["transient"].get::<bool>(), Some(true));
        let background = hints(&parameters("Summary", "Body", false));
        assert!(!background.contains_key("transient"));
    }

    #[test]
    fn bodies_are_plain_text() {
        let body = |text| {
            parameters("Couldn't open D&D", text, true)
                .child_value(4)
                .get::<String>()
                .unwrap()
        };
        assert_eq!(
            body("Could not find the program 'a<b>'"),
            "Could not find the program 'a&lt;b&gt;'"
        );
        assert_eq!(body("D&D &amp; more"), "D&amp;D &amp;amp; more");
        // The summary is plain text by the specification.
        assert_eq!(
            parameters("Couldn't open D&D", "", true)
                .child_value(3)
                .get::<String>(),
            Some("Couldn't open D&D".to_string())
        );
    }
}
