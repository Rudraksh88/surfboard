//! The dock's WebKit context: frontend serving + web-process memory policy.
//!
//! Serving: `DOCK_URL` overrides everything (any http base, e.g. a vite dev
//! server). Without it, debug builds default to the local vite server —
//! unchanged dev workflow — while release builds serve the built frontend
//! (`frontend/dist`, or the packaged copy under /usr/share) in-process over
//! the custom `dock://` scheme, so the shipped dock needs no server at all.
//!
//! Memory: WebKit's web process sizes its heaps and caches by what the machine
//! allows; the audit measured ~400MB PSS steady-state for a dock UI. The
//! pressure settings give the web process a ceiling so WebKit trims caches and
//! collects instead of sprawling. Kill threshold 0 disables the kill switch —
//! a dead web process would be a dead dock.
//!
//! The ceiling must sit ABOVE the working set, not inside it. WebKit derives its
//! policy thresholds as fractions of the limit — conservative 0.33, strict 0.5 —
//! and polls the footprint (`resident - shared`) every 30s. The first limit here
//! was 384MiB, which put strict at 192MiB while the dock's own footprint runs
//! 150-220MiB: the process crossed into strict every minute or so, and each
//! crossing runs `releaseMemory(Critical::Yes)` — jettison all JIT code, drop
//! decoded images, purge font/glyph caches, synchronous GC. Scrubbing the icons
//! re-warmed all of it continuously so it never showed; a dock that had been
//! hidden (dodge/auto-hide) paid the whole re-warm on the next reveal, as a
//! ~190ms main-thread block plus a tail of missed frames. Measured, 6-38s hidden:
//! 384MiB -> max frame 181-214ms; this limit -> 10-11ms, zero missed frames.

/// Ceiling for the web process, in MiB. Keep it ~4x the steady-state footprint so
/// the conservative threshold (0.33 of this) stays out of reach in normal use;
/// it is a sprawl backstop, not a working budget. `SURFBOARD_WEB_MEM_MIB`
/// overrides it for measurement (0 = no pressure settings at all).

use std::path::PathBuf;

use gtk4::gio;
use gtk4::glib;
use webkit6::{MemoryPressureSettings, WebContext};

const WEB_PROCESS_MEMORY_LIMIT_MIB: u32 = 1024;
const VITE_BASE: &str = "http://127.0.0.1:5173";

/// The one WebContext every dock webview attaches to (dock + settings), so the
/// scheme handler and the memory policy govern all of them.
pub fn web_context() -> WebContext {
    // 0 drops the pressure settings entirely (WebKit's own default: RAM size,
    // capped at 3GB) — the control arm when re-measuring the reveal cost.
    let limit = std::env::var("SURFBOARD_WEB_MEM_MIB")
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .unwrap_or(WEB_PROCESS_MEMORY_LIMIT_MIB);
    let context = if limit == 0 {
        WebContext::builder().build()
    } else {
        let mut pressure = MemoryPressureSettings::new();
        pressure.set_memory_limit(limit);
        pressure.set_kill_threshold(0.0);
        WebContext::builder()
            .memory_pressure_settings(&pressure)
            .build()
    };
    if std::env::var_os("DOCK_URL").is_none() && !cfg!(debug_assertions) {
        register_dist_scheme(&context);
    }
    context
}

/// URL for one of the frontend's pages ("index.html", "settings.html").
pub fn page_url(page: &str) -> String {
    if let Ok(base) = std::env::var("DOCK_URL") {
        // 127.0.0.1 (not localhost) so we always hit the same vite server
        // rather than whichever IP stack `localhost` happens to resolve to.
        format!("{}/{page}", base.trim_end_matches('/'))
    } else if cfg!(debug_assertions) {
        format!("{VITE_BASE}/{page}")
    } else {
        format!("dock://app/{page}")
    }
}

/// Packaged copy first, then the repo-relative build for local release runs.
fn dist_dir() -> Option<PathBuf> {
    let share = PathBuf::from("/usr/share/surfboard/frontend");
    if share.join("index.html").is_file() {
        return Some(share);
    }
    let repo = std::env::current_exe()
        .ok()?
        .parent()?
        .parent()?
        .parent()?
        .join("frontend/dist");
    repo.join("index.html").is_file().then_some(repo)
}

fn register_dist_scheme(context: &WebContext) {
    let Some(root) = dist_dir() else {
        eprintln!(
            "[webhost] release build but no frontend dist found \
             (build frontend/ or set DOCK_URL); the dock will show nothing"
        );
        return;
    };
    context.register_uri_scheme("dock", move |request| {
        let path = request.path().map(|p| p.to_string()).unwrap_or_default();
        let rel = path.trim_start_matches('/');
        let rel = if rel.is_empty() { "index.html" } else { rel };
        if rel.split('/').any(|segment| segment == "..") {
            request.finish_error(&mut glib::Error::new(
                gio::IOErrorEnum::NotFound,
                "path traversal refused",
            ));
            return;
        }
        match std::fs::read(root.join(rel)) {
            Ok(bytes) => {
                let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(bytes));
                request.finish(&stream, -1, Some(mime_for(rel)));
            }
            Err(error) => {
                request.finish_error(&mut glib::Error::new(
                    gio::IOErrorEnum::NotFound,
                    &format!("{rel}: {error}"),
                ));
            }
        }
    });
}

fn mime_for(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or_default() {
        "html" => "text/html",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "json" | "map" => "application/json",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_urls_follow_the_serving_policy() {
        // Without DOCK_URL the profile decides: vite in debug, dock:// in
        // release (cargo test --release runs the release branch).
        if std::env::var_os("DOCK_URL").is_some() {
            return;
        }
        let (index, settings) = if cfg!(debug_assertions) {
            (
                format!("{VITE_BASE}/index.html"),
                format!("{VITE_BASE}/settings.html"),
            )
        } else {
            (
                "dock://app/index.html".to_string(),
                "dock://app/settings.html".to_string(),
            )
        };
        assert_eq!(page_url("index.html"), index);
        assert_eq!(page_url("settings.html"), settings);
    }

    #[test]
    fn mime_table_covers_the_dist_output() {
        assert_eq!(mime_for("assets/index-abc123.js"), "text/javascript");
        assert_eq!(mime_for("settings.html"), "text/html");
        assert_eq!(mime_for("assets/style.css"), "text/css");
        assert_eq!(mime_for("unknown.bin"), "application/octet-stream");
    }
}
