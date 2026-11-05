//! Icons for the QML dock surface (docs/qml-dock-port.md, slice 1).
//!
//! The resolver hands each icon over as the icon file's `file://` URL, or as
//! a `data:` URL when the user pasted one (src/apps.rs). The surface's process
//! should not decode 1024 px sources, so each icon is decoded once into a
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
    /// Icon key (`icon_key`) → master file URL (None: could not be decoded).
    memo: RefCell<HashMap<u64, Option<String>>>,
    /// Icon URL → its last master: an icon file deleted from disk keeps its
    /// tile for the session, as the resolver's cached answer does until
    /// Reload Icon (src/apps.rs).
    last: RefCell<HashMap<String, String>>,
}

impl DockIcons {
    pub fn new() -> Self {
        Self {
            dir: glib::user_cache_dir().join("surfboard/dock-icons"),
            memo: RefCell::new(HashMap::new()),
            last: RefCell::new(HashMap::new()),
        }
    }

    /// Every `icon` field in `json` holding an icon (`is_icon`) becomes its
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
                        Value::String(text) if key == "icon" && is_icon(text) => {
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
            BASE64_STANDARD.encode(include_bytes!("../assets/app-icon.png"))
        );
        let stack_arrow = format!(
            "data:image/svg+xml;base64,{}",
            BASE64_STANDARD.encode(include_bytes!("../assets/stack-close.svg"))
        );
        serde_json::json!({
            "app_icon": self.master_url(&app_icon),
            "stack_arrow": self.master_url(&stack_arrow),
        })
    }

    fn master_url(&self, icon: &str) -> Option<String> {
        let Some(key) = icon_key(icon) else {
            return self.last.borrow().get(icon).cloned();
        };
        let found = self.memo.borrow().get(&key).cloned();
        let url = found.unwrap_or_else(|| {
            let path = self.dir.join(format!("{key:016x}-v{VERSION}.png"));
            let url = (path.is_file() || self.render(icon, &path))
                .then(|| format!("file://{}", path.display()));
            self.memo.borrow_mut().insert(key, url.clone());
            url
        });
        if let Some(url) = &url {
            if icon.starts_with("file://") {
                self.last.borrow_mut().insert(icon.to_string(), url.clone());
            }
        }
        url
    }

    fn render(&self, icon: &str, path: &std::path::Path) -> bool {
        let Some((bytes, vector)) = icon_bytes(icon) else {
            return false;
        };
        let Some(image) = decode(&bytes, vector, MASTER) else {
            eprintln!("[dock-icons] could not decode {}", icon_label(icon));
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

/// An icon as the resolver hands it over: the icon file's `file://` URL, or a
/// `data:image/…` URL (a pasted override, the surface's own art).
pub(crate) fn is_icon(text: &str) -> bool {
    text.starts_with("data:image/") || text.starts_with("file://")
}

/// A key for an icon's rendering that changes with its source: a data URL's
/// own text, a file's path, size and modification time (an edited or
/// replaced file renders again). None for a file that cannot be read.
pub(crate) fn icon_key(icon: &str) -> Option<u64> {
    let mut hasher = DefaultHasher::new();
    if icon.starts_with("data:") {
        icon.hash(&mut hasher);
    } else {
        let path = crate::apps::file_url_path(icon)?;
        let metadata = std::fs::metadata(&path).ok()?;
        ("file", &path, metadata.len(), metadata.modified().ok()).hash(&mut hasher);
    }
    Some(hasher.finish())
}

/// An icon's bytes, and whether they are a vector (SVG).
pub(crate) fn icon_bytes(icon: &str) -> Option<(Vec<u8>, bool)> {
    if icon.starts_with("data:") {
        return data_url_bytes(icon);
    }
    let path = crate::apps::file_url_path(icon)?;
    if std::fs::metadata(&path).ok()?.len() > crate::apps::MAX_ICON_BYTES {
        return None;
    }
    let vector = path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
    Some((std::fs::read(&path).ok()?, vector))
}

/// What a log line names an icon by: a file's path, a data URL's type.
fn icon_label(icon: &str) -> String {
    match crate::apps::file_url_path(icon) {
        Some(path) => path.display().to_string(),
        None => format!("a {} icon", icon.split(',').next().unwrap_or("")),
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
    fn file_icons_render_once_and_again_when_the_file_changes() {
        let root = std::env::temp_dir().join(format!("surfboard-dock-file-icons-{}", std::process::id()));
        let icons = DockIcons {
            dir: root.join("masters"),
            memo: RefCell::new(HashMap::new()),
            last: RefCell::new(HashMap::new()),
        };
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("an icon (1).png");
        let green = Pixbuf::new(Colorspace::Rgb, true, 8, 8, 4).unwrap();
        green.fill(0x00ff00ff);
        green.savev(&source, "png", &[]).unwrap();
        let url = gtk4::gio::File::for_path(&source).uri().to_string();
        assert!(is_icon(&url));
        let json = serde_json::json!([{"icon": url}]).to_string();
        let first: Value = serde_json::from_str(&icons.localize(&json)).unwrap();
        let master = first[0]["icon"].as_str().unwrap().to_string();
        let image = Pixbuf::from_file(master.trim_start_matches("file://")).unwrap();
        assert_eq!((image.width(), image.height()), (8, 8), "squared, not upscaled");
        assert_eq!(icons.localize(&json), first.to_string(), "the same file answers from the memo");
        // Replaced with other content: a new key, a new master.
        std::thread::sleep(std::time::Duration::from_millis(20));
        let wide = Pixbuf::new(Colorspace::Rgb, true, 8, 16, 4).unwrap();
        wide.fill(0xff0000ff);
        wide.savev(&source, "png", &[]).unwrap();
        let second: Value = serde_json::from_str(&icons.localize(&json)).unwrap();
        assert_ne!(second[0]["icon"], first[0]["icon"]);
        // A file deleted from disk keeps its last tile for the session; one
        // never seen is the fallback tile.
        std::fs::remove_file(&source).unwrap();
        let gone: Value = serde_json::from_str(&icons.localize(&json)).unwrap();
        assert_eq!(gone[0]["icon"], second[0]["icon"]);
        let never = gtk4::gio::File::for_path(root.join("never.png")).uri().to_string();
        let unseen: Value =
            serde_json::from_str(&icons.localize(&serde_json::json!([{"icon": never}]).to_string())).unwrap();
        assert!(unseen[0]["icon"].is_null());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn localize_replaces_only_data_urls() {
        let icons = DockIcons {
            dir: std::env::temp_dir().join(format!("surfboard-dock-icons-test-{}", std::process::id())),
            memo: RefCell::new(HashMap::new()),
            last: RefCell::new(HashMap::new()),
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
