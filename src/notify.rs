//! Desktop notifications through the freedesktop service, as `notify-send`
//! posts them: every message from the dock and its helpers that the user
//! should see (docs/dock-notifications.md). Each failure posts its own
//! notification: replacing one still on screen shows nothing new, so a repeat
//! would look like a silent failure. Main thread only.

use std::collections::HashMap;

use zbus::zvariant::Value;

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

/// The session bus, shared by the host's D-Bus calls (GIO's `bus_get_sync`
/// singleton). None without a session bus.
pub fn session_bus() -> Option<zbus::Connection> {
    static BUS: std::sync::OnceLock<Option<zbus::Connection>> = std::sync::OnceLock::new();
    BUS.get_or_init(|| match zbus::blocking::Connection::session() {
        Ok(connection) => Some(connection.into_inner()),
        Err(error) => {
            eprintln!("[notify] no session bus: {error}");
            None
        }
    })
    .clone()
}

fn post(summary: &str, body: &str, transient: bool) {
    let Some(connection) = session_bus() else {
        return;
    };
    let (summary, body) = (summary.to_string(), body.to_string());
    crate::rt::spawn(async move {
        let reply = connection
            .call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &parameters(&summary, &body, transient),
            )
            .await;
        if let Err(error) = reply {
            eprintln!("[notify] {error}");
        }
    });
}

type Parameters<'a> = (&'a str, u32, &'a str, &'a str, String, Vec<String>, HashMap<&'a str, Value<'a>>, i32);

/// Posted as Surfboard: its desktop entry gives Plasma the name, the icon and
/// the per-app notification settings. Bodies are plain text (KIO's errors,
/// file names, an app's output); Plasma reads them as markup, so they are
/// escaped.
fn parameters<'a>(summary: &'a str, body: &str, transient: bool) -> Parameters<'a> {
    let mut hints = HashMap::from([("desktop-entry", Value::from("dock.surfboard.app"))]);
    if transient {
        hints.insert("transient", Value::from(true));
    }
    ("Surfboard", 0u32, "surfboard", summary, escape_markup(body), Vec::new(), hints, -1i32)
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
        use zbus::zvariant::Type;
        assert_eq!(<Parameters<'_> as Type>::SIGNATURE.to_string(), "(susssasa{sv}i)");
        let action = parameters("Summary", "Body", true);
        // Never replacing one: each failure pops up.
        assert_eq!(action.1, 0);
        assert_eq!(action.6["desktop-entry"], Value::from("dock.surfboard.app"));
        assert_eq!(action.6["transient"], Value::from(true));
        let background = parameters("Summary", "Body", false);
        assert!(!background.6.contains_key("transient"));
    }

    #[test]
    fn bodies_are_plain_text() {
        let body = |text| parameters("Couldn't open D&D", text, true).4;
        assert_eq!(body("Could not find the program 'a<b>'"), "Could not find the program 'a&lt;b&gt;'");
        assert_eq!(body("D&D &amp; more"), "D&amp;D &amp;amp; more");
        // The summary is plain text by the specification.
        assert_eq!(parameters("Couldn't open D&D", "", true).3, "Couldn't open D&D");
    }
}
