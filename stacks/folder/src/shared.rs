//! Thumbnails other programs made (Dolphin through KIO, Gwenview, GNOME), in
//! the freedesktop Thumbnail Managing Standard's cache, `$XDG_CACHE_HOME/
//! thumbnails`. Read-only, for files the adapter cannot preview itself (PDF,
//! HEIC, SVG, fonts...): a thumbnail counts only when the standard's checks
//! hold, its URI and the source's modification time and size. Nothing here
//! writes to that cache.

use std::fs::File;
use std::io::BufReader;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use md5::{Digest, Md5};

/// The standard's sizes nearest our 256 px edge first: `large` is 256, the
/// others are scaled down; `normal` (128) would be scaled up.
const SIZES: &[&str] = &["large", "x-large", "xx-large"];

/// The shared cache: `$XDG_CACHE_HOME/thumbnails`, else `~/.cache/thumbnails`.
pub fn root() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|base| base.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
    Some(base.join("thumbnails"))
}

/// A valid thumbnail of `source` (an absolute path, modified `mtime` seconds
/// after the epoch, `size` bytes) that another program left in `root`.
pub fn find(root: &Path, source: &Path, mtime: i64, size: u64) -> Option<PathBuf> {
    let raw = [b"file://", source.as_os_str().as_bytes()].concat();
    // Programs disagree on the URI they hash: KIO and GLib escape it as
    // QUrl::url() does, Gwenview hashes it as it is.
    let mut uris: Vec<Vec<u8>> = qurl(source).into_iter().map(String::into_bytes).collect();
    if !uris.contains(&raw) {
        uris.push(raw.clone());
    }
    for uri in &uris {
        let name: String = Md5::digest(uri).iter().map(|b| format!("{b:02x}")).collect();
        for size_dir in SIZES {
            let path = root.join(size_dir).join(format!("{name}.png"));
            if valid(&path, &raw, mtime, size) {
                return Some(path);
            }
        }
    }
    None
}

/// `QUrl::fromLocalFile(path).url()`: unreserved characters, sub-delims, `:`,
/// `@` and `/` as they are, every other byte (UTF-8 for the rest) as `%XX`.
/// None for a name that is not UTF-8, which KIO cannot name exactly.
fn qurl(path: &Path) -> Option<String> {
    let bytes = path.as_os_str().as_bytes();
    std::str::from_utf8(bytes).ok()?;
    let mut uri = String::from("file://");
    for &byte in bytes {
        if byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/".contains(&byte) {
            uri.push(byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    Some(uri)
}

fn unescape(text: &[u8]) -> Vec<u8> {
    let hex = |b: u8| (b as char).to_digit(16);
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let escaped = text.get(at + 1..at + 3).and_then(|h| Some(hex(h[0])? * 16 + hex(h[1])?));
        match (text[at], escaped) {
            (b'%', Some(value)) => {
                out.push(value as u8);
                at += 3;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    out
}

/// The standard's checks: `Thumb::URI` names the source (escaped or not),
/// `Thumb::MTime` is its modification time, `Thumb::Size` (if present) its size.
fn valid(path: &Path, raw: &[u8], mtime: i64, size: u64) -> bool {
    let Some(text) = text_chunks(path) else { return false };
    let get = |key: &str| text.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_slice());
    let number = |value: &[u8]| std::str::from_utf8(value).ok()?.trim().parse::<i64>().ok();
    get("Thumb::URI").is_some_and(|uri| unescape(uri) == unescape(raw))
        && get("Thumb::MTime").and_then(number) == Some(mtime)
        && get("Thumb::Size").is_none_or(|value| number(value) == i64::try_from(size).ok())
}

/// A PNG's text before its image data, from all three chunk types (KIO
/// writes `Thumb::URI` compressed): keyword and bytes as written.
fn text_chunks(path: &Path) -> Option<Vec<(String, Vec<u8>)>> {
    let reader = png::Decoder::new(BufReader::new(File::open(path).ok()?)).read_info().ok()?;
    let info = reader.info();
    // tEXt and zTXt hold Latin-1: each char is the byte that was written.
    let latin1 = |text: String| text.chars().map(|c| c as u8).collect::<Vec<u8>>();
    let mut out: Vec<(String, Vec<u8>)> =
        info.uncompressed_latin1_text.iter().map(|t| (t.keyword.clone(), latin1(t.text.clone()))).collect();
    out.extend(info.compressed_latin1_text.iter().filter_map(|t| Some((t.keyword.clone(), latin1(t.get_text().ok()?)))));
    out.extend(info.utf8_text.iter().filter_map(|t| Some((t.keyword.clone(), t.get_text().ok()?.into_bytes()))));
    Some(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::MetadataExt;

    /// A PNG with `text`, as KIO writes it: `Thumb::URI` compressed (zTXt),
    /// the rest plain (tEXt).
    pub(crate) fn thumbnail(path: &Path, width: u32, height: u32, text: &[(&str, String)]) {
        let file = std::io::BufWriter::new(fs::File::create({
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            path
        }).unwrap());
        let mut encoder = png::Encoder::new(file, width, height);
        encoder.set_color(png::ColorType::Rgba);
        for (key, value) in text {
            if *key == "Thumb::URI" {
                encoder.add_ztxt_chunk(key.to_string(), value.clone()).unwrap();
            } else {
                encoder.add_text_chunk(key.to_string(), value.clone()).unwrap();
            }
        }
        let pixels: Vec<u8> = [200u8, 30, 30, 255].repeat((width * height) as usize);
        encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    }

    fn md5_name(uri: &str) -> String {
        Md5::digest(uri.as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>() + ".png"
    }

    /// A valid thumbnail of `source` in `root`'s `size` folder, as KIO names it.
    pub(crate) fn kio_thumbnail(root: &Path, size: &str, source: &Path, width: u32, height: u32) -> PathBuf {
        let uri = qurl(source).unwrap();
        let meta = fs::metadata(source).unwrap();
        let path = root.join(size).join(md5_name(&uri));
        let text = [("Thumb::URI", uri), ("Thumb::MTime", meta.mtime().to_string()), ("Thumb::Size", meta.len().to_string())];
        thumbnail(&path, width, height, &text);
        path
    }

    #[test]
    fn uris_as_qurl_writes_them() {
        // Expected values printed by PyQt6's QUrl.fromLocalFile(path).toString(FullyEncoded).
        let cases = [
            ("/t/a b(1)!$&'*+,;=:@~.png", "file:///t/a%20b(1)!$&'*+,;=:@~.png"),
            ("/t/é ü.png", "file:///t/%C3%A9%20%C3%BC.png"),
            ("/t/日本.png", "file:///t/%E6%97%A5%E6%9C%AC.png"),
            ("/t/a%20b.png", "file:///t/a%2520b.png"),
            ("/t/[x]#?\"<>\\^`{|}.png", "file:///t/%5Bx%5D%23%3F%22%3C%3E%5C%5E%60%7B%7C%7D.png"),
            ("/t/tab\tx\x7f", "file:///t/tab%09x%7F"),
        ];
        for (path, uri) in cases {
            assert_eq!(qurl(Path::new(path)).as_deref(), Some(uri), "{path}");
        }
        assert_eq!(qurl(Path::new(std::ffi::OsStr::from_bytes(b"/t/caf\xe9"))), None);
        assert_eq!(unescape(b"file:///t/a%20b%2x%"), b"file:///t/a b%2x%");
    }

    #[test]
    fn only_thumbnails_that_pass_the_standards_checks() {
        let root = std::env::temp_dir().join(format!("surfboard-shared-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let source = root.join("files/report (final).pdf");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, b"%PDF-1.7").unwrap();
        let meta = fs::metadata(&source).unwrap();
        let (mtime, size) = (meta.mtime(), meta.len());
        let cache = root.join("thumbnails");
        let kio = qurl(&source).unwrap();
        let text = |uri: &str, mtime: i64, size: Option<u64>| {
            let mut text = vec![("Thumb::URI", uri.to_string()), ("Thumb::MTime", mtime.to_string())];
            text.extend(size.map(|s| ("Thumb::Size", s.to_string())));
            text
        };
        assert_eq!(find(&cache, &source, mtime, size), None);
        // Stale, wrong size, another file's URI: none of them count.
        let large = cache.join("large").join(md5_name(&kio));
        for wrong in [text(&kio, mtime - 1, Some(size)), text(&kio, mtime, Some(size + 1)), text("file:///elsewhere.pdf", mtime, None)] {
            thumbnail(&large, 181, 256, &wrong);
            assert_eq!(find(&cache, &source, mtime, size), None, "{wrong:?}");
        }
        // An x-large one stands in for a missing large one; large is preferred.
        fs::remove_file(&large).unwrap();
        let bigger = cache.join("x-large").join(md5_name(&kio));
        thumbnail(&bigger, 362, 512, &text(&kio, mtime, Some(size)));
        assert_eq!(find(&cache, &source, mtime, size), Some(bigger));
        thumbnail(&large, 181, 256, &text(&kio, mtime, None));
        assert_eq!(find(&cache, &source, mtime, size), Some(large.clone()));
        // Gwenview's: the raw URI hashed, and written unescaped.
        fs::remove_dir_all(&cache).unwrap();
        let raw = format!("file://{}", source.display());
        let gwenview = cache.join("large").join(md5_name(&raw));
        thumbnail(&gwenview, 181, 256, &text(&raw, mtime, Some(size)));
        assert_eq!(find(&cache, &source, mtime, size), Some(gwenview));
        fs::remove_dir_all(root).unwrap();
    }
}
