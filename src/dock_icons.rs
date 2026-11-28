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
use serde_json::Value;

const MASTER: i32 = 512;
/// Bump when the master's rendering changes, so old files are not reused.
/// 2: rendered by resvg and the image crate, not gdk-pixbuf
/// (docs/gtk-free-host.md).
const VERSION: u32 = 2;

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
            dir: crate::xdg::user_cache_dir().join("surfboard/dock-icons"),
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
        let Some(png) = master.to_png() else {
            return false;
        };
        if std::fs::write(&partial, png).is_err() {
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

/// A decoded icon: straight (not premultiplied) RGBA8, row-major.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    /// The image as a PNG, as `gdk_pixbuf_save(…, "png")` would hold it.
    pub(crate) fn to_png(&self) -> Option<Vec<u8>> {
        use image::ImageEncoder;
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(&self.rgba, self.width, self.height, image::ExtendedColorType::Rgba8)
            .ok()?;
        Some(out)
    }
}

/// Decoded rasters are refused past this many px a side.
const MAX_SOURCE_PX: u32 = 8192;

/// The size `decode` renders at: the long side to `size`, vectors up or
/// down, rasters down only; each side rounded, at least 1 (the GTK host's
/// `connect_size_prepared`).
fn fit(width: f64, height: f64, vector: bool, size: i32) -> (u32, u32) {
    let (width, height) = (width.max(1.0), height.max(1.0));
    let long = width.max(height);
    let scale = if vector { size as f64 / long } else { (size as f64 / long).min(1.0) };
    (((width * scale).round() as u32).max(1), ((height * scale).round() as u32).max(1))
}

/// Decode at most `size` px on the long side: vectors at exactly `size`,
/// rasters scaled down only. The decoder is picked by the bytes, as
/// gdk-pixbuf sniffed them: PNG, JPEG and WebP through the image crate,
/// anything else as SVG (or SVGZ) through resvg (docs/gtk-free-host.md).
pub(crate) fn decode(bytes: &[u8], vector: bool, size: i32) -> Option<Image> {
    if image::guess_format(bytes).is_err() {
        return decode_svg(bytes, vector, size);
    }
    let (sw, sh, rgba) = decode_raster(bytes)?;
    let (w, h) = fit(sw as f64, sh as f64, vector, size);
    let rgba = if (w, h) == (sw, sh) {
        rgba
    } else if w <= sw && h <= sh {
        crate::icon_resample::area_resample(&rgba, sw, sh, w, h)
    } else {
        // Raster bytes under a vector's name take the vector rule: enlarged,
        // bilinear, as gdk-pixbuf's loader scales.
        let source = image::RgbaImage::from_raw(sw, sh, rgba)?;
        image::imageops::resize(&source, w, h, image::imageops::FilterType::Triangle).into_raw()
    };
    Some(Image { width: w, height: h, rgba })
}

fn decode_raster(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut decoder = reader.into_decoder().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SOURCE_PX);
    limits.max_image_height = Some(MAX_SOURCE_PX);
    limits.max_alloc = Some(MAX_SOURCE_PX as u64 * MAX_SOURCE_PX as u64 * 8);
    image::ImageDecoder::set_limits(&mut decoder, limits).ok()?;
    let rgba = image::DynamicImage::from_decoder(decoder).ok()?.into_rgba8();
    let (width, height) = rgba.dimensions();
    Some((width, height, rgba.into_raw()))
}

/// Render an SVG at its fitted size, aspect kept (`xMidYMid meet`), as
/// librsvg's pixbuf loader renders into the size it is given.
fn decode_svg(bytes: &[u8], vector: bool, size: i32) -> Option<Image> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).ok()?;
    let intrinsic = tree.size();
    let (w, h) = fit(intrinsic.width() as f64, intrinsic.height() as f64, vector, size);
    let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
    let scale = (w as f32 / intrinsic.width()).min(h as f32 / intrinsic.height());
    let transform = tiny_skia::Transform::from_row(
        scale,
        0.0,
        0.0,
        scale,
        (w as f32 - intrinsic.width() * scale) / 2.0,
        (h as f32 - intrinsic.height() * scale) / 2.0,
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let mut rgba = pixmap.take();
    crate::icon_resample::unpremultiply(&mut rgba);
    Some(Image { width: w, height: h, rgba })
}

/// Centre the image on a transparent square of its long side (contain fit).
pub(crate) fn square(image: &Image) -> Option<Image> {
    let (width, height) = (image.width, image.height);
    if width == height {
        return Some(image.clone());
    }
    let side = width.max(height);
    let (x0, y0) = (((side - width) / 2) as usize, ((side - height) / 2) as usize);
    let mut rgba = vec![0u8; (side * side * 4) as usize];
    let row = (width * 4) as usize;
    for y in 0..height as usize {
        let at = ((y + y0) * side as usize + x0) * 4;
        rgba[at..at + row].copy_from_slice(&image.rgba[y * row..(y + 1) * row]);
    }
    Some(Image { width: side, height: side, rgba })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn data_url(mime: &str, bytes: &[u8]) -> String {
        format!("data:{mime};base64,{}", BASE64_STANDARD.encode(bytes))
    }

    /// A PNG of one colour.
    pub(crate) fn png(width: u32, height: u32, px: [u8; 4]) -> Vec<u8> {
        let rgba: Vec<u8> = (0..width * height).flat_map(|_| px).collect();
        Image { width, height, rgba }.to_png().unwrap()
    }

    fn png_size(path: &str) -> (u32, u32) {
        let image = image::open(path).unwrap();
        (image.width(), image.height())
    }

    #[test]
    fn masters_are_square_contain_fit_and_never_upscaled() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="24"><rect width="48" height="24" fill="red"/></svg>"#;
        let vector = decode(svg, true, MASTER).expect("svg decodes");
        assert_eq!((vector.width, vector.height), (512, 256));
        let master = square(&vector).unwrap();
        assert_eq!((master.width, master.height), (512, 512));
        // Transparent above and below the centred 2:1 image.
        let row = |y: u32| master.rgba[(y * master.width * 4) as usize + 3];
        assert_eq!(row(10), 0);
        assert_eq!(row(256), 255);
        assert_eq!(&master.rgba[((256 * 512 + 256) * 4) as usize..][..4], &[255, 0, 0, 255]);

        let raster = decode(&png(40, 40, [255, 0, 0, 255]), false, MASTER).unwrap();
        assert_eq!((raster.width, raster.height), (40, 40), "rasters are not upscaled");
        let big = decode(&png(2048, 1024, [10, 20, 30, 255]), false, MASTER).unwrap();
        assert_eq!((big.width, big.height), (512, 256), "large rasters shrink by area");
        assert_eq!(&big.rgba[..4], &[10, 20, 30, 255]);
        assert!(decode(b"not an image", false, MASTER).is_none());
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
        std::fs::write(&source, png(8, 4, [0, 255, 0, 255])).unwrap();
        let url = crate::uri::File::for_path(&source).uri();
        assert!(is_icon(&url));
        let json = serde_json::json!([{"icon": url}]).to_string();
        let first: Value = serde_json::from_str(&icons.localize(&json)).unwrap();
        let master = first[0]["icon"].as_str().unwrap().to_string();
        assert_eq!(png_size(master.trim_start_matches("file://")), (8, 8), "squared, not upscaled");
        assert_eq!(icons.localize(&json), first.to_string(), "the same file answers from the memo");
        // Replaced with other content: a new key, a new master.
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&source, png(16, 4, [255, 0, 0, 255])).unwrap();
        let second: Value = serde_json::from_str(&icons.localize(&json)).unwrap();
        assert_ne!(second[0]["icon"], first[0]["icon"]);
        // A file deleted from disk keeps its last tile for the session; one
        // never seen is the fallback tile.
        std::fs::remove_file(&source).unwrap();
        let gone: Value = serde_json::from_str(&icons.localize(&json)).unwrap();
        assert_eq!(gone[0]["icon"], second[0]["icon"]);
        let never = crate::uri::File::for_path(root.join("never.png")).uri();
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
        let png = png(4, 4, [0, 255, 0, 255]);
        let json = serde_json::json!([
            {"id": "a", "icon": data_url("image/png", &png), "icon_override": {"value": data_url("image/png", &png)}},
            {"id": "b", "icon": "folder", "desktop_actions": [{"icon": "document-new"}]},
            {"id": "c", "icon": "data:image/png;base64,bm90IGFuIGltYWdl"},
        ])
        .to_string();
        let out: Value = serde_json::from_str(&icons.localize(&json)).unwrap();
        let url = out[0]["icon"].as_str().unwrap();
        assert!(url.starts_with("file://") && url.ends_with(&format!("-v{VERSION}.png")), "{url}");
        assert!(std::path::Path::new(url.trim_start_matches("file://")).is_file());
        assert!(out[0]["icon_override"]["value"].as_str().unwrap().starts_with("data:image/png"));
        assert_eq!(out[1]["icon"], "folder");
        assert_eq!(out[1]["desktop_actions"][0]["icon"], "document-new");
        assert!(out[2]["icon"].is_null(), "undecodable icons become the fallback tile");
        let _ = std::fs::remove_dir_all(&icons.dir);
    }
    /// The user's icons against the GTK host's gdk-pixbuf masters in the
    /// real cache (read only): `cargo test --bin surfboard -- --ignored
    /// --nocapture user_masters`. Compares premultiplied RGBA, so colour
    /// under full transparency does not count (docs/gtk-free-host.md).
    #[test]
    #[ignore = "reads the user's pins and icon cache"]
    fn user_masters_against_gdk_pixbuf() {
        let cache = crate::xdg::home_dir().join(".cache/surfboard/dock-icons");
        let pins: Value =
            serde_json::from_str(&std::fs::read_to_string(crate::xdg::home_dir().join(".config/surfboard/pins.json")).unwrap())
                .unwrap();
        let mut resolver = crate::apps::Resolver::new();
        let mut sources: Vec<(String, String)> = Vec::new();
        for pin in pins["pins"].as_array().unwrap() {
            let label = pin["source"]["app_id"].as_str().or(pin["source"]["path"].as_str()).unwrap_or("?").to_string();
            let url = if let (Some(src), Some(value)) = (pin["icon"]["src"].as_str(), pin["icon"]["value"].as_str()) {
                resolver.resolve_icon_override(src, value).ok()
            } else if let Some(app_id) = pin["source"]["app_id"].as_str() {
                let task = crate::wl::Task {
                    uuid: String::new(),
                    title: String::new(),
                    app_id: app_id.to_string(),
                    pid: None,
                    resource_name: String::new(),
                    process: crate::process::Identity::default(),
                    active: false,
                    minimized: false,
                    fullscreen_above_dock: false,
                    state: 0,
                    desktops: Vec::new(),
                    geometry: crate::wl::WindowGeometry::default(),
                };
                resolver.enrich(&task).icon
            } else if let Some(folder) = pin["source"]["path"].as_str() {
                crate::folder_icon::presentation(&mut resolver, folder).1
            } else {
                None
            };
            if let Some(url) = url.filter(|url| is_icon(url)) {
                sources.push((label, url));
            }
        }
        let assets = [
            ("app-icon (asset)", format!("data:image/png;base64,{}", BASE64_STANDARD.encode(include_bytes!("../assets/app-icon.png")))),
            ("stack-close (asset)", format!("data:image/svg+xml;base64,{}", BASE64_STANDARD.encode(include_bytes!("../assets/stack-close.svg")))),
        ];
        sources.extend(assets.into_iter().map(|(label, url)| (label.to_string(), url)));
        println!("{:<34} {:>5} {:>4} {:>7} {:>7} {:>7}  source", "icon", "side", "max", "mean", ">2 %", ">8 %");
        let (mut compared, mut missing) = (0, 0);
        for (label, url) in &sources {
            let Some(key) = icon_key(url) else { continue };
            let old_path = cache.join(format!("{key:016x}-v1.png"));
            let Ok(old) = image::open(&old_path) else {
                missing += 1;
                println!("{label:<34} no gdk-pixbuf master ({})", old_path.display());
                continue;
            };
            let old = old.into_rgba8();
            let (bytes, vector) = icon_bytes(url).unwrap();
            let new = square(&decode(&bytes, vector, MASTER).unwrap()).unwrap();
            assert_eq!((new.width, new.height), old.dimensions(), "{label}: same size");
            let premul = |px: &[u8]| -> [i32; 4] {
                let a = px[3] as i32;
                [px[0] as i32 * a / 255, px[1] as i32 * a / 255, px[2] as i32 * a / 255, a]
            };
            let (mut max, mut sum, mut over2, mut over8) = (0i32, 0u64, 0usize, 0usize);
            for (a, b) in old.as_raw().chunks_exact(4).zip(new.rgba.chunks_exact(4)) {
                let (a, b) = (premul(a), premul(b));
                let d = (0..4).map(|i| (a[i] - b[i]).abs()).max().unwrap();
                max = max.max(d);
                sum += (0..4).map(|i| (a[i] - b[i]).unsigned_abs() as u64).sum::<u64>();
                over2 += (d > 2) as usize;
                over8 += (d > 8) as usize;
            }
            if let Some(dir) = std::env::var_os("SURFBOARD_MASTER_DUMP") {
                // Side by side on grey: gdk-pixbuf, resvg/image, |difference| x4.
                let side = new.width as usize;
                let mut sheet = vec![0u8; side * 3 * side * 4];
                for (i, (a, b)) in old.as_raw().chunks_exact(4).zip(new.rgba.chunks_exact(4)).enumerate() {
                    let (x, y) = (i % side, i / side);
                    let over = |px: &[u8]| -> [u8; 3] {
                        let a = px[3] as u32;
                        [0, 1, 2].map(|c| ((px[c] as u32 * a + 128 * (255 - a)) / 255) as u8)
                    };
                    let (pa, pb) = (premul(a), premul(b));
                    let d = (0..4).map(|c| (pa[c] - pb[c]).abs()).max().unwrap();
                    let diff = [(d * 4).min(255) as u8; 3];
                    for (column, rgb) in [over(a), over(b), diff].into_iter().enumerate() {
                        let at = (y * side * 3 + column * side + x) * 4;
                        sheet[at..at + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                    }
                }
                let name = label.replace(['/', ' '], "_");
                let png = Image { width: (side * 3) as u32, height: side as u32, rgba: sheet }.to_png().unwrap();
                std::fs::write(std::path::Path::new(&dir).join(format!("{name}.png")), png).unwrap();
            }
            let pixels = (new.width * new.height) as f64;
            let source = crate::apps::file_url_path(url).map(|p| p.display().to_string()).unwrap_or_else(|| "data URL".into());
            println!(
                "{label:<34} {:>5} {max:>4} {:>7.3} {:>7.3} {:>7.3}  {source}",
                new.width,
                sum as f64 / (pixels * 4.0),
                over2 as f64 * 100.0 / pixels,
                over8 as f64 * 100.0 / pixels,
            );
            compared += 1;
        }
        println!("compared {compared}, without a gdk-pixbuf master {missing}");
    }
}
