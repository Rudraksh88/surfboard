//! xdg-desktop-portal file chooser (`org.freedesktop.portal.FileChooser`).
//!
//! Preset import/export needs a file picker, and the dock has no business
//! drawing one: the portal hands back the desktop's own chooser — the exact
//! dialog the edit card's "Choose File…" already opens through
//! `QT_QPA_PLATFORMTHEME=xdgdesktopportal`, so both file paths in the app look
//! the same. Going through D-Bus directly (rather than `GTK_USE_PORTAL=1`)
//! keeps the switch scoped to these two calls instead of re-routing every
//! GtkSettings lookup in the dock process.
//!
//! Threading follows `mpris.rs`: blocking zbus on a throwaway thread — a
//! chooser sits open for as long as the user browses, which must never be on
//! the GTK loop — with the outcome delivered back over an async-channel the
//! caller awaits inside `glib::spawn_future_local`.

use std::collections::HashMap;
use std::path::PathBuf;

use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::zvariant::{OwnedValue, Value};
use zbus::MatchRule;

const PORTAL_BUS: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const FILE_CHOOSER_IFACE: &str = "org.freedesktop.portal.FileChooser";
const REQUEST_IFACE: &str = "org.freedesktop.portal.Request";

/// What to ask the portal for.
pub enum Request {
    /// Pick an existing file to read.
    Open { title: String },
    /// Pick a destination, prefilled with `suggested` as the file name.
    Save { title: String, suggested: String },
}

/// One chooser session's result. `Cancelled` is a normal answer, not a failure,
/// and says nothing to the user.
pub enum Outcome {
    Picked(PathBuf),
    Cancelled,
    Failed(String),
}

/// Open the chooser off-thread. The receiver yields exactly one `Outcome`.
pub fn choose_file(request: Request) -> async_channel::Receiver<Outcome> {
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let outcome = match run(request) {
            Ok(outcome) => outcome,
            Err(error) => {
                eprintln!("[portal] file chooser failed: {error}");
                Outcome::Failed("The desktop's file chooser is unavailable.".into())
            }
        };
        let _ = tx.send_blocking(outcome);
    });
    rx
}

fn run(request: Request) -> zbus::Result<Outcome> {
    let connection = Connection::session()?;
    let token = handle_token();
    let expected = request_path(&connection, &token);

    // Subscribe BEFORE the call: the portal is free to answer the moment it
    // returns, and a Response delivered while we were still building the match
    // rule would hang this thread forever.
    let mut responses = MessageIterator::for_match_rule(
        MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(REQUEST_IFACE)?
            .member("Response")?
            .path(expected.as_str())?
            .build(),
        &connection,
        Some(1),
    )?;

    let proxy = Proxy::new(&connection, PORTAL_BUS, PORTAL_PATH, FILE_CHOOSER_IFACE)?;
    let mut options: HashMap<&str, Value> = HashMap::new();
    options.insert("handle_token", Value::from(token.as_str()));
    options.insert("modal", Value::from(true));
    options.insert("filters", json_filters());
    // No parent handle: gdk4 0.9 exposes no `export_handle`, so there is no
    // xdg-foreign token to hand over. The chooser opens unparented — the same
    // deal the edit card's picker already has.
    let handle: zbus::zvariant::OwnedObjectPath = match &request {
        Request::Open { title } => proxy.call("OpenFile", &("", title.as_str(), &options))?,
        Request::Save { title, suggested } => {
            options.insert("current_name", Value::from(suggested.as_str()));
            proxy.call("SaveFile", &("", title.as_str(), &options))?
        }
    };

    // Portal versions before 0.9 ignored `handle_token` and minted their own
    // path. Re-subscribe if the returned handle is not the one we predicted.
    if handle.as_str() != expected {
        responses = MessageIterator::for_match_rule(
            MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .interface(REQUEST_IFACE)?
                .member("Response")?
                .path(handle.as_str())?
                .build(),
            &connection,
            Some(1),
        )?;
    }

    let Some(message) = responses.next() else {
        return Ok(Outcome::Failed("The file chooser closed unexpectedly.".into()));
    };
    let (code, results) = message?
        .body()
        .deserialize::<(u32, HashMap<String, OwnedValue>)>()?;
    if code != 0 {
        return Ok(Outcome::Cancelled);
    }
    let uri = results
        .get("uris")
        .and_then(|uris| Vec::<String>::try_from(uris.clone()).ok())
        .and_then(|uris| uris.into_iter().next());
    match uri.as_deref().and_then(local_path) {
        Some(path) => Ok(Outcome::Picked(path)),
        None => Ok(Outcome::Failed("That location is not a local file.".into())),
    }
}

/// `a(sa(us))` — one filter, one glob rule (rule type 0 = glob, 1 = mime).
fn json_filters() -> Value<'static> {
    let rules = vec![(0u32, "*.json".to_string())];
    Value::from(vec![("Surfboard preset".to_string(), rules)])
}

/// Per-call token. The portal builds the Request object path from it, so it
/// only has to be unique within this connection's lifetime.
fn handle_token() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!(
        "surfboard{}",
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

/// The object path the portal will use for our request: the sender's unique
/// name with the leading ':' dropped and every '.' turned into '_'.
fn request_path(connection: &Connection, token: &str) -> String {
    let sender = connection
        .unique_name()
        .map(|name| name.as_str().trim_start_matches(':').replace('.', "_"))
        .unwrap_or_default();
    format!("/org/freedesktop/portal/desktop/request/{sender}/{token}")
}

/// `file://` URI -> path, percent-decoding on the way. Anything else (a remote
/// `smb://` share the chooser happily offers) has no path we can read.
fn local_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    // Strip an (empty, i.e. localhost) authority; a non-empty one is remote.
    let rest = match rest.find('/') {
        Some(0) => rest,
        _ => return None,
    };
    let bytes = rest.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    Some(PathBuf::from(String::from_utf8(out).ok()?))
}

#[cfg(test)]
mod tests {
    use super::local_path;
    use std::path::PathBuf;

    #[test]
    fn file_uris_decode_to_paths_and_remote_ones_do_not() {
        assert_eq!(
            local_path("file:///home/u/My%20Preset.surfboard.json"),
            Some(PathBuf::from("/home/u/My Preset.surfboard.json"))
        );
        assert_eq!(
            local_path("file:///home/u/100%25%20night.json"),
            Some(PathBuf::from("/home/u/100% night.json"))
        );
        assert_eq!(local_path("smb://server/share/x.json"), None);
        assert_eq!(local_path("file://server/share/x.json"), None);
    }
}
