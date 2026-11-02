//! Icons for the QML dock surface (docs/qml-dock-port.md, slice 1).
//!
//! The resolver hands the page each icon as a `data:` URL (src/apps.rs). The
//! surface's JSON channel should not carry megabytes of base64, and its process
//! should not decode 1024 px sources, so each data URL is decoded once into a
//! master PNG under `~/.cache/surfboard/dock-icons`: square, contain-fit, at
//! most 512 px (vectors always at 512, rasters never upscaled). The payload
//! then carries the master's file URL; QML renders the exact device size from
//! it with Qt's area-averaging smooth scale.

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use base64::prelude::*;
use gtk4::gdk_pixbuf::{Colorspace, Pixbuf, PixbufLoader};
use gtk4::glib;
use gtk4::prelude::*;
use serde_json::Value;

const MASTER: i32 = 512;
/// Bump when the master's rendering changes, so old files are not reused.
const VERSION: u32 = 1;

pub struct DockIcons {
    dir: PathBuf,
    /// Data URL hash → file URL (None: the icon could not be decoded).
    memo: RefCell<HashMap<u64, Option<String>>>,
}

impl DockIcons {
    pub fn new() -> Self {
        Self { dir: glib::user_cache_dir().join("surfboard/dock-icons"), memo: RefCell::new(HashMap::new()) }
    }

    /// Every `icon` field in `json` holding a `data:image/…` URL becomes its
    /// master's file URL, or null when it cannot be decoded (the surface's
    /// fallback tile). Other fields (`icon_override`'s raw value) stay.
    pub fn localize(&self, json: &str) -> String {
        let Ok(mut value) = serde_json::from_str::<Value>(json) else {
            return json.to_string();
        };
        self.walk(&mut value);
        value.to_string()
    }

    fn walk(&self, value: &mut Value) {
        match value {
            Value::Array(items) => items.iter_mut().for_each(|item| self.walk(item)),
            Value::Object(fields) => {
                for (key, field) in fields.iter_mut() {
                    match field {
                        Value::String(text) if key == "icon" && text.starts_with("data:image/") => {
                            *field = self.master_url(text).map_or(Value::Null, Value::String);
                        }
                        _ => self.walk(field),
                    }
                }
            }
            _ => {}
        }
    }

    /// The surface's own art, as master file URLs: the dock menu's header icon
    /// (the app icon) and a folder pin's stack close arrow.
    pub fn assets(&self) -> Value {
        let app_icon = format!(
            "data:image/png;base64,{}",
            BASE64_STANDARD.encode(include_bytes!("../frontend/src/assets/app-icon.png"))
        );
        let stack_arrow = format!(
            "data:image/svg+xml;base64,{}",
            BASE64_STANDARD.encode(include_bytes!("../frontend/src/assets/stack-close.svg"))
        );
        serde_json::json!({
            "app_icon": self.master_url(&app_icon),
            "stack_arrow": self.master_url(&stack_arrow),
        })
    }

    fn master_url(&self, data_url: &str) -> Option<String> {
        let mut hasher = DefaultHasher::new();
        data_url.hash(&mut hasher);
        let key = hasher.finish();
        if let Some(found) = self.memo.borrow().get(&key) {
            return found.clone();
        }
        let path = self.dir.join(format!("{key:016x}-v{VERSION}.png"));
        let url = (path.is_file() || self.render(data_url, &path))
            .then(|| format!("file://{}", path.display()));
        self.memo.borrow_mut().insert(key, url.clone());
        url
    }

    fn render(&self, data_url: &str, path: &std::path::Path) -> bool {
        let Some((bytes, vector)) = data_url_bytes(data_url) else {
            return false;
        };
        let Some(image) = decode(&bytes, vector, MASTER) else {
            eprintln!("[dock-icons] could not decode a {} icon", data_url.split(',').next().unwrap_or(""));
            return false;
        };
        let Some(master) = square(&image) else {
            return false;
        };
        let _ = std::fs::create_dir_all(&self.dir);
        let partial = path.with_extension("png.part");
        if master.savev(&partial, "png", &[]).is_err() {
            return false;
        }
        std::fs::rename(&partial, path).is_ok()
    }
}

/// A `data:image/…` URL's bytes, and whether they are a vector (SVG).
pub(crate) fn data_url_bytes(data_url: &str) -> Option<(Vec<u8>, bool)> {
    let (header, payload) = data_url.split_once(',')?;
    let bytes = if header.ends_with(";base64") {
        BASE64_STANDARD.decode(payload).ok()?
    } else {
        payload.as_bytes().to_vec()
    };
    Some((bytes, header.starts_with("data:image/svg")))
}

/// Decode at most `size` px on the long side: vectors at exactly `size`,
/// rasters scaled down only.
pub(crate) fn decode(bytes: &[u8], vector: bool, size: i32) -> Option<Pixbuf> {
    let loader = PixbufLoader::new();
    loader.connect_size_prepared(move |loader, width, height| {
        let (width, height) = (width.max(1), height.max(1));
        let long = width.max(height) as f64;
        let scale = if vector { size as f64 / long } else { (size as f64 / long).min(1.0) };
        loader.set_size(
            ((width as f64 * scale).round() as i32).max(1),
            ((height as f64 * scale).round() as i32).max(1),
        );
    });
    loader.write(bytes).ok()?;
    loader.close().ok()?;
    loader.pixbuf()
}

/// Centre the image on a transparent square of its long side (contain fit).
pub(crate) fn square(image: &Pixbuf) -> Option<Pixbuf> {
    let (width, height) = (image.width(), image.height());
    let side = width.max(height);
    if width == height && image.has_alpha() {
        return Some(image.clone());
    }
    let canvas = Pixbuf::new(Colorspace::Rgb, true, 8, side, side)?;
    canvas.fill(0);
    let source = if image.has_alpha() { image.clone() } else { image.add_alpha(false, 0, 0, 0).ok()? };
    source.copy_area(0, 0, width, height, &canvas, (side - width) / 2, (side - height) / 2);
    Some(canvas)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data_url(mime: &str, bytes: &[u8]) -> String {
        format!("data:{mime};base64,{}", BASE64_STANDARD.encode(bytes))
    }

    #[test]
    fn masters_are_square_contain_fit_and_never_upscaled() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="24"><rect width="48" height="24" fill="red"/></svg>"#;
        let vector = decode(svg, true, MASTER).expect("svg decodes");
        assert_eq!((vector.width(), vector.height()), (512, 256));
        let master = square(&vector).unwrap();
        assert_eq!((master.width(), master.height()), (512, 512));
        // Transparent above and below the centred 2:1 image.
        let pixels = master.read_pixel_bytes();
        let row = |y: i32| pixels[(y * master.rowstride()) as usize + 3];
        assert_eq!(row(10), 0);
        assert_eq!(row(256), 255);

        let small = Pixbuf::new(Colorspace::Rgb, true, 8, 40, 40).unwrap();
        small.fill(0xff0000ff);
        let png = small.save_to_bufferv("png", &[]).unwrap();
        let raster = decode(&png, false, MASTER).unwrap();
        assert_eq!((raster.width(), raster.height()), (40, 40), "rasters are not upscaled");
    }

    #[test]
    fn localize_replaces_only_data_urls() {
        let icons = DockIcons {
            dir: std::env::temp_dir().join(format!("surfboard-dock-icons-test-{}", std::process::id())),
            memo: RefCell::new(HashMap::new()),
        };
        let small = Pixbuf::new(Colorspace::Rgb, true, 8, 4, 4).unwrap();
        small.fill(0x00ff00ff);
        let png = small.save_to_bufferv("png", &[]).unwrap();
        let json = serde_json::json!([
            {"id": "a", "icon": data_url("image/png", &png), "icon_override": {"value": data_url("image/png", &png)}},
            {"id": "b", "icon": "folder", "desktop_actions": [{"icon": "document-new"}]},
            {"id": "c", "icon": "data:image/png;base64,bm90IGFuIGltYWdl"},
        ])
        .to_string();
        let out: Value = serde_json::from_str(&icons.localize(&json)).unwrap();
        let url = out[0]["icon"].as_str().unwrap();
        assert!(url.starts_with("file://") && url.ends_with("-v1.png"), "{url}");
        assert!(std::path::Path::new(url.trim_start_matches("file://")).is_file());
        assert!(out[0]["icon_override"]["value"].as_str().unwrap().starts_with("data:image/png"));
        assert_eq!(out[1]["icon"], "folder");
        assert_eq!(out[1]["desktop_actions"][0]["icon"], "document-new");
        assert!(out[2]["icon"].is_null(), "undecodable icons become the fallback tile");
        let _ = std::fs::remove_dir_all(&icons.dir);
    }
}
