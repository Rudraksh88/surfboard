//! Desktop notifications through the freedesktop service, as `notify-send`
//! posts them, for errors the user should see outside the dock.

use std::collections::HashMap;

use gtk4::gio;
use gtk4::glib::{self, variant::ToVariant};

/// Post an error notification as Surfboard (its desktop entry gives Plasma the
/// name, the icon and the per-app notification settings). Transient: it pops
/// up and is not kept in the history. Failures are only logged.
pub fn error(summary: &str, body: &str) {
    let connection = match gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
        Ok(connection) => connection,
        Err(error) => {
            eprintln!("[notify] no session bus: {error}");
            return;
        }
    };
    let hints = HashMap::from([
        ("desktop-entry".to_string(), "surfboard".to_variant()),
        ("transient".to_string(), true.to_variant()),
    ]);
    let parameters = (
        "Surfboard",
        0u32,
        "surfboard",
        summary,
        body,
        Vec::<String>::new(),
        hints,
        -1i32,
    )
        .to_variant();
    connection.call(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "Notify",
        Some(&parameters),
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
