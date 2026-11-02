//! Icons for the QML Settings window (docs/qml-dock-port.md, slice 7 stage 3).
//!
//! The application catalog carries each app's icon as the resolver's `data:`
//! URL (src/apps.rs): the icon file itself, often a 1024 px PNG or a large
//! SVG. Files and menus draws them at 20 px. Decoding the sources there cost
//! the QML window about 110 MiB for 20 real icons, half of it Qt SVG's renders
//! of the vector ones (measured). So each icon is rasterised once, off the GTK
//! thread, to a square PNG of at most SIZE px (vectors at SIZE, rasters never
//! upscaled), and the window gets that as a small `data:` URL instead.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

use base64::prelude::*;
use serde_json::Value;

use crate::dock_icons::{data_url_bytes, decode, square};

mod worker;
pub(crate) use worker::{request, Request};

/// Covers the 20 px tile up to a device pixel ratio of 3.
pub const SIZE: i32 = 64;

/// Source data URL hash → small data URL (None: it could not be decoded).
/// The host keeps each source's rendering across Settings opens.
static MEMO: LazyLock<Mutex<HashMap<u64, Option<String>>>> = LazyLock::new(Default::default);

/// Every `icon` field in `json` holding a `data:image/…` URL becomes the small
/// rendering, or null when it cannot be decoded (the row's initial). Slow on
/// first sight of an icon: the worker calls this off the GTK thread. A
/// cancelled request finishes its current icon, then stops before the next.
fn slim(json: &str, cancelled: &AtomicBool) -> Option<String> {
    slim_with(json, cancelled, small)
}

fn slim_with(
    json: &str,
    cancelled: &AtomicBool,
    mut icon: impl FnMut(&str) -> Option<String>,
) -> Option<String> {
    if cancelled.load(Ordering::Relaxed) {
        return None;
    }
    let Ok(mut value) = serde_json::from_str::<Value>(json) else {
        return Some(json.to_string());
    };
    walk(&mut value, cancelled, &mut icon)?;
    if cancelled.load(Ordering::Relaxed) {
        return None;
    }
    Some(value.to_string())
}

fn walk(
    value: &mut Value,
    cancelled: &AtomicBool,
    icon: &mut impl FnMut(&str) -> Option<String>,
) -> Option<()> {
    if cancelled.load(Ordering::Relaxed) {
        return None;
    }
    match value {
        Value::Array(items) => {
            for item in items {
                walk(item, cancelled, icon)?;
            }
        }
        Value::Object(fields) => {
            for (key, field) in fields.iter_mut() {
                if cancelled.load(Ordering::Relaxed) {
                    return None;
                }
                match field {
                    Value::String(text) if key == "icon" && text.starts_with("data:image/") => {
                        *field = icon(text).map_or(Value::Null, Value::String);
                    }
                    _ => walk(field, cancelled, icon)?,
                }
            }
        }
        _ => {}
    }
    Some(())
}

fn small(data_url: &str) -> Option<String> {
    let mut hasher = DefaultHasher::new();
    data_url.hash(&mut hasher);
    let key = hasher.finish();
    if let Some(found) = MEMO.lock().ok()?.get(&key) {
        return found.clone();
    }
    let rendered = render(data_url);
    if let Ok(mut memo) = MEMO.lock() {
        memo.insert(key, rendered.clone());
    }
    rendered
}

fn render(data_url: &str) -> Option<String> {
    let (bytes, vector) = data_url_bytes(data_url)?;
    let image = decode(&bytes, vector, SIZE)?;
    let png = square(&image)?.save_to_bufferv("png", &[]).ok()?;
    Some(format!("data:image/png;base64,{}", BASE64_STANDARD.encode(png)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk4::gdk_pixbuf::{Colorspace, Pixbuf, PixbufLoader};
    use gtk4::prelude::*;

    fn slim_now(json: &str) -> String {
        slim(json, &AtomicBool::new(false)).unwrap()
    }

    fn data_url(mime: &str, bytes: &[u8]) -> String {
        format!("data:{mime};base64,{}", BASE64_STANDARD.encode(bytes))
    }

    fn size_of(url: &str) -> (i32, i32) {
        let (bytes, vector) = data_url_bytes(url).unwrap();
        assert!(!vector && url.starts_with("data:image/png;base64,"));
        let loader = PixbufLoader::new();
        loader.write(&bytes).unwrap();
        loader.close().unwrap();
        let image = loader.pixbuf().unwrap();
        (image.width(), image.height())
    }

    #[test]
    fn icons_become_small_square_pngs() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="512"><rect width="1024" height="512" fill="red"/></svg>"#;
        let big = Pixbuf::new(Colorspace::Rgb, true, 8, 900, 900).unwrap();
        big.fill(0x336699ff);
        let small_png = Pixbuf::new(Colorspace::Rgb, false, 8, 40, 30).unwrap();
        small_png.fill(0x00ff00ff);
        let json = serde_json::json!([
            {"app_id": "a", "name": "A", "icon": data_url("image/svg+xml", svg)},
            {"app_id": "b", "name": "B", "icon": data_url("image/png", &big.save_to_bufferv("png", &[]).unwrap())},
            {"app_id": "c", "name": "C", "icon": data_url("image/png", &small_png.save_to_bufferv("png", &[]).unwrap())},
            {"app_id": "d", "name": "D", "icon": "data:image/png;base64,bm90IGFuIGltYWdl"},
            {"app_id": "e", "name": "E", "icon": null},
        ])
        .to_string();
        let out: Value = serde_json::from_str(&slim_now(&json)).unwrap();
        assert_eq!(size_of(out[0]["icon"].as_str().unwrap()), (SIZE, SIZE), "vectors render at SIZE");
        assert_eq!(size_of(out[1]["icon"].as_str().unwrap()), (SIZE, SIZE), "large rasters shrink");
        assert_eq!(size_of(out[2]["icon"].as_str().unwrap()), (40, 40), "small rasters are squared, not upscaled");
        assert!(out[3]["icon"].is_null(), "undecodable icons become the row's initial");
        assert!(out[4]["icon"].is_null());
        assert_eq!(out[1]["name"], "B");
        assert!(out[1]["icon"].as_str().unwrap().len() < 16 * 1024);
        // a second pass answers from the memo with the same URLs
        assert_eq!(slim_now(&json), out.to_string());
    }

    #[test]
    fn other_payloads_pass_through() {
        assert_eq!(slim_now("not json"), "not json");
        let json = r#"[{"app_id":"x","name":"X","icon":"folder"}]"#;
        let out: Value = serde_json::from_str(&slim_now(json)).unwrap();
        assert_eq!(out, serde_json::from_str::<Value>(json).unwrap());
    }

    #[test]
    fn cancellation_finishes_the_current_icon_but_skips_the_rest() {
        let cancelled = AtomicBool::new(false);
        let mut calls = 0;
        let json = r#"[{"icon":"data:image/png;base64,a"},{"icon":"data:image/png;base64,b"}]"#;
        let result = slim_with(json, &cancelled, |_| {
            calls += 1;
            cancelled.store(true, Ordering::Relaxed);
            Some("rendered".to_string())
        });
        assert!(result.is_none());
        assert_eq!(calls, 1);
        // Already cancelled requests do not start even their first icon.
        assert!(slim_with(json, &cancelled, |_| panic!("cancelled decode")).is_none());
    }
}
