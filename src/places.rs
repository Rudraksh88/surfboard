//! Places / Devices provider for file-manager menus (context-menu slice 4,
//! docs/context-menu.md). No KDE deps by design:
//!
//! - Places + Remote come from KDE's own bookmark store,
//!   `$XDG_DATA_HOME/user-places.xbel` (XBEL). File order is kept, `isHidden`
//!   entries are dropped, and entries scoped to another app (`OnlyInApp`) are
//!   skipped. `<separator>` elements are device *placeholders* (UDI metadata),
//!   not visual separators — skipped; live devices come from GIO instead.
//! - Devices are the mounted GIO mounts (our stand-in for Solid).
//!
//! The whole list ships to the frontend via `window.__dock.setPlaces` (global,
//! not per-app); the per-app `is_file_manager` gate travels with app meta.

use gtk4::gio;
use gtk4::gio::prelude::*;
use gtk4::glib;
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

/// One entry of the "Places" submenu, as shipped to the frontend.
#[derive(Clone, PartialEq, serde::Serialize)]
pub struct PlaceDto {
    /// "places" | "remote" | "devices" — the submenu group header it sits under.
    pub group: &'static str,
    pub label: String,
    /// Freedesktop icon-theme name (resolved by the Qt menu helper); may be "".
    pub icon: String,
    pub uri: String,
}

pub fn xbel_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let data = std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share"));
    std::path::PathBuf::from(data).join("user-places.xbel")
}

/// Full provider snapshot: xbel places + remote, then live mounts.
pub fn snapshot() -> Vec<PlaceDto> {
    let mut out = std::fs::read_to_string(xbel_path())
        .map(|text| parse_xbel(&text))
        .unwrap_or_default();
    out.extend(devices());
    out
}

/// Scheme -> group. None = an entry the dock's Places menu deliberately skips
/// (KFilePlacesModel's Recent / Search / Tags rows; slice 5 owns recents).
fn group_for_scheme(scheme: &str) -> Option<&'static str> {
    match scheme {
        "file" | "trash" | "desktop" => Some("places"),
        "recentlyused" | "timeline" | "baloosearch" | "tags" | "applications" => None,
        _ => Some("remote"), // remote:/, smb, sftp, ftp, nfs, fish, webdav, ...
    }
}

/// Parse user-places.xbel, keeping file order. Pure (unit-tested).
pub fn parse_xbel(text: &str) -> Vec<PlaceDto> {
    #[derive(Default)]
    struct Bookmark {
        href: String,
        title: String,
        icon: String,
        hidden: bool,
        only_in_app: String,
    }

    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut out = Vec::new();
    let mut current: Option<Bookmark> = None;
    // which text-bearing element we're inside of (title / isHidden / OnlyInApp);
    // text accumulates in text_buf because entity refs (&amp;) arrive as
    // separate GeneralRef events splitting the surrounding Text events
    let mut text_field: Option<&'static str> = None;
    let mut text_buf = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let name = e.name();
                match name.as_ref() {
                    b"bookmark" => {
                        let mut b = Bookmark::default();
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"href" {
                                b.href = attr
                                    .normalized_value(XmlVersion::Explicit1_0)
                                    .unwrap_or_default()
                                    .into_owned();
                            }
                        }
                        current = Some(b);
                    }
                    b"bookmark:icon" => {
                        if let Some(b) = current.as_mut() {
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"name" {
                                    b.icon = attr
                                        .normalized_value(XmlVersion::Explicit1_0)
                                        .unwrap_or_default()
                                        .into_owned();
                                }
                            }
                        }
                    }
                    b"title" => {
                        text_field = Some("title");
                        text_buf.clear();
                    }
                    b"isHidden" => {
                        text_field = Some("hidden");
                        text_buf.clear();
                    }
                    b"OnlyInApp" => {
                        text_field = Some("only_in_app");
                        text_buf.clear();
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(t)) => {
                if text_field.is_some() {
                    text_buf.push_str(&t.xml_content(XmlVersion::Explicit1_0).unwrap_or_default());
                }
            }
            Ok(Event::GeneralRef(r)) => {
                if text_field.is_some() {
                    if let Ok(Some(ch)) = r.resolve_char_ref() {
                        text_buf.push(ch); // &#38; / &#x26;
                    } else if let Ok(name) = r.decode() {
                        if let Some(s) = quick_xml::escape::resolve_predefined_entity(&name) {
                            text_buf.push_str(s); // &amp; &lt; &gt; &quot; &apos;
                        }
                    }
                }
            }
            Ok(Event::End(e)) => {
                match e.name().as_ref() {
                    b"title" | b"isHidden" | b"OnlyInApp" => {
                        if let (Some(field), Some(b)) = (text_field.take(), current.as_mut()) {
                            match field {
                                "title" => b.title = std::mem::take(&mut text_buf),
                                "hidden" => b.hidden = text_buf == "true",
                                "only_in_app" => b.only_in_app = std::mem::take(&mut text_buf),
                                _ => {}
                            }
                        }
                    }
                    b"bookmark" => {
                        if let Some(b) = current.take() {
                            if b.hidden || b.href.is_empty() || !b.only_in_app.is_empty() {
                                continue;
                            }
                            let scheme = b.href.split(':').next().unwrap_or_default();
                            let Some(group) = group_for_scheme(scheme) else {
                                continue;
                            };
                            out.push(PlaceDto {
                                group,
                                label: if b.title.is_empty() { b.href.clone() } else { b.title },
                                icon: b.icon,
                                uri: b.href,
                            });
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break, // malformed store -> ship what parsed so far
            _ => {}
        }
    }
    out
}

/// Mounted GIO mounts as the Devices group. Main-thread only (GIO singleton).
pub fn devices() -> Vec<PlaceDto> {
    let monitor = gio::VolumeMonitor::get();
    monitor
        .mounts()
        .into_iter()
        .filter(|m| !m.is_shadowed())
        .map(|m| PlaceDto {
            group: "devices",
            label: m.name().to_string(),
            icon: icon_theme_name(&m.icon()),
            uri: m.root().uri().to_string(),
        })
        .collect()
}

/// First themed-icon name of a GIcon (the Qt helper resolves it), else "".
fn icon_theme_name(icon: &gio::Icon) -> String {
    icon.downcast_ref::<gio::ThemedIcon>()
        .and_then(|t| t.names().first().map(|n| n.to_string()))
        .unwrap_or_default()
}

/// Process-lifetime guards for the XBEL and mount-list subscriptions.
pub struct WatchGuards {
    _file_monitor: Option<gio::FileMonitor>,
    _volume_monitor: gio::VolumeMonitor,
}

/// Watch the xbel store + the mount list; call `changed` on any change. The
/// returned guards must stay alive. Recompute + JSON-dedupe happens at the
/// call site, so bursty signals (mount added + changed) collapse there.
pub fn watch(changed: impl Fn() + Clone + 'static) -> WatchGuards {
    let file = gio::File::for_path(xbel_path());
    // KDE rewrites the xbel atomically, so WATCH_MOVES is required. Failure is
    // non-fatal: the initial snapshot and mount updates remain useful even when
    // the backend cannot monitor this filesystem.
    let file_monitor = match file.monitor(
        gio::FileMonitorFlags::WATCH_MOVES,
        None::<&gio::Cancellable>,
    ) {
        Ok(monitor) => {
            let changed = changed.clone();
            monitor.connect_changed(move |_, _, _, _| changed());
            Some(monitor)
        }
        Err(err) => {
            eprintln!("[places] cannot watch {:?}: {err}", xbel_path());
            None
        }
    };
    let volume_monitor = gio::VolumeMonitor::get();
    for signal in ["mount-added", "mount-removed", "mount-changed"] {
        let changed = changed.clone();
        volume_monitor.connect_local(signal, false, move |_| {
            changed();
            None::<glib::Value>
        });
    }
    WatchGuards {
        _file_monitor: file_monitor,
        _volume_monitor: volume_monitor,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE xbel>
<xbel xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks">
 <info><metadata owner="http://www.kde.org"><GroupState-Places-IsHidden>false</GroupState-Places-IsHidden></metadata></info>
 <bookmark href="file:///home/u">
  <title>Home</title>
  <info><metadata owner="http://freedesktop.org"><bookmark:icon name="user-home"/></metadata>
        <metadata owner="http://www.kde.org"><isSystemItem>true</isSystemItem></metadata></info>
 </bookmark>
 <bookmark href="file:///home/u/D&amp;D">
  <title>D&amp;D</title>
  <info><metadata owner="http://freedesktop.org"><bookmark:icon name="folder"/></metadata></info>
 </bookmark>
 <bookmark href="file:///home/u/secret">
  <title>Secret</title>
  <info><metadata owner="http://www.kde.org"><isHidden>true</isHidden></metadata></info>
 </bookmark>
 <bookmark href="file:///home/u/Desktop">
  <title>Scoped</title>
  <info><metadata owner="http://www.kde.org"><OnlyInApp>kdenlive</OnlyInApp></metadata></info>
 </bookmark>
 <bookmark href="">
  <title>Broken</title>
 </bookmark>
 <separator>
  <info><metadata owner="http://www.kde.org"><UDI>/org/freedesktop/UDisks2/x</UDI></metadata></info>
 </separator>
 <bookmark href="trash:/">
  <title>Trash</title>
  <info><metadata owner="http://freedesktop.org"><bookmark:icon name="user-trash"/></metadata></info>
 </bookmark>
 <bookmark href="recentlyused:/files">
  <title>Recent Files</title>
 </bookmark>
 <bookmark href="remote:/">
  <title>Network</title>
  <info><metadata owner="http://freedesktop.org"><bookmark:icon name="folder-network"/></metadata></info>
 </bookmark>
 <bookmark href="smb://nas/share">
  <title>NAS</title>
 </bookmark>
</xbel>"#;

    #[test]
    fn keeps_order_and_filters_hidden_scoped_and_placeholder_entries() {
        let places = parse_xbel(SAMPLE);
        let labels: Vec<&str> = places.iter().map(|p| p.label.as_str()).collect();
        // Secret (isHidden), Scoped (OnlyInApp), Broken (empty href),
        // Recent Files (recentlyused scheme) and the separator are all gone
        assert_eq!(labels, ["Home", "D&D", "Trash", "Network", "NAS"]);
    }

    #[test]
    fn classifies_groups_and_unescapes_entities() {
        let places = parse_xbel(SAMPLE);
        let by_label = |l: &str| places.iter().find(|p| p.label == l).unwrap();
        assert_eq!(by_label("Home").group, "places");
        assert_eq!(by_label("Home").icon, "user-home");
        assert_eq!(by_label("Trash").group, "places");
        assert_eq!(by_label("Network").group, "remote");
        assert_eq!(by_label("NAS").group, "remote");
        assert_eq!(by_label("D&D").uri, "file:///home/u/D&D");
    }

    #[test]
    fn malformed_or_missing_store_degrades_to_empty() {
        assert!(parse_xbel("<xbel><bookmark").is_empty());
        assert!(parse_xbel("").is_empty());
    }
}
