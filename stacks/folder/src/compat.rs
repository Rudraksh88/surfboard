//! What the Python adapter wrote, byte for byte, where something outside this
//! process depends on it: file URIs (the QML side keys rows by them), JSON
//! strings (the preview cache's file names hash one), and pathlib's path text.
//! File names are bytes; Python saw them as `str` with surrogate escapes
//! (U+DC80 + byte for each byte that is not valid UTF-8).

use std::cmp::Ordering;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

/// The code points Python's `os.fsdecode` gives for `bytes`.
pub fn py_chars(bytes: &[u8]) -> impl Iterator<Item = u32> + '_ {
    let mut rest = bytes;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        match std::str::from_utf8(rest) {
            Ok(text) => {
                let c = text.chars().next()?;
                rest = &rest[c.len_utf8()..];
                Some(c as u32)
            }
            Err(error) if error.valid_up_to() > 0 => {
                let text = std::str::from_utf8(&rest[..error.valid_up_to()]).ok()?;
                let c = text.chars().next()?;
                rest = &rest[c.len_utf8()..];
                Some(c as u32)
            }
            Err(_) => {
                let byte = rest[0];
                rest = &rest[1..];
                Some(0xDC00 + byte as u32)
            }
        }
    })
}

/// Python's `str` ordering of two file names.
pub fn py_cmp(a: &[u8], b: &[u8]) -> Ordering {
    py_chars(a).cmp(py_chars(b))
}

/// `json.dumps(str)` with Python's defaults (`ensure_ascii=True`).
pub fn json_str(bytes: &[u8], out: &mut String) {
    out.push('"');
    for c in py_chars(bytes) {
        match c {
            0x22 => out.push_str("\\\""),
            0x5C => out.push_str("\\\\"),
            0x0A => out.push_str("\\n"),
            0x0D => out.push_str("\\r"),
            0x09 => out.push_str("\\t"),
            0x08 => out.push_str("\\b"),
            0x0C => out.push_str("\\f"),
            0x20..=0x7E => out.push(c as u8 as char),
            0x10000.. => {
                let v = c - 0x10000;
                out.push_str(&format!("\\u{:04x}\\u{:04x}", 0xD800 + (v >> 10), 0xDC00 + (v & 0x3FF)));
            }
            _ => out.push_str(&format!("\\u{c:04x}")),
        }
    }
    out.push('"');
}

/// `repr(float)` as `json.dumps` writes it: shortest round trip, `1.0` not `1`.
pub fn py_float(value: f64) -> String {
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 1e16 {
        format!("{value:.1}")
    } else {
        format!("{value}")
    }
}

/// A JSON value written the way Python's `json.dumps` writes it.
pub enum Json {
    Str(Vec<u8>),
    Int(i128),
    Float(f64),
    Bool(bool),
    Arr(Vec<Json>),
    Obj(Vec<(&'static str, Json)>),
}

impl Json {
    pub fn str(text: impl AsRef<[u8]>) -> Self {
        Json::Str(text.as_ref().to_vec())
    }

    pub fn dump(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    fn write(&self, out: &mut String) {
        match self {
            Json::Str(bytes) => json_str(bytes, out),
            Json::Int(value) => out.push_str(&value.to_string()),
            Json::Float(value) => out.push_str(&py_float(*value)),
            Json::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Json::Arr(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    item.write(out);
                }
                out.push(']');
            }
            Json::Obj(fields) => {
                out.push('{');
                for (i, (key, value)) in fields.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    json_str(key.as_bytes(), out);
                    out.push_str(": ");
                    value.write(out);
                }
                out.push('}');
            }
        }
    }
}

/// `str(Path(path).expanduser().absolute())`: `~` expanded, made absolute
/// against the working directory, empty and `.` components dropped; `..` and
/// symlinks stay as they are.
pub fn absolute(path: &OsStr) -> PathBuf {
    let bytes = path.as_bytes();
    let mut text: Vec<u8> = if bytes == b"~" || bytes.starts_with(b"~/") {
        let home = std::env::var_os("HOME").unwrap_or_default();
        [home.as_bytes(), &bytes[1..]].concat()
    } else {
        bytes.to_vec()
    };
    if !text.starts_with(b"/") {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        text = [cwd.as_os_str().as_bytes(), b"/", &text].concat();
    }
    // POSIX keeps a leading `//` (implementation-defined root), as pathlib does.
    let root: &[u8] = if text.starts_with(b"//") && !text.starts_with(b"///") { b"//" } else { b"/" };
    let parts: Vec<&[u8]> = text
        .split(|&b| b == b'/')
        .filter(|part| !part.is_empty() && *part != b".")
        .collect();
    let mut normalized = root.to_vec();
    normalized.extend(parts.join(&b'/'));
    PathBuf::from(OsString::from_vec(normalized))
}

/// `os.path.join(folder, name)` for a normalized folder and a directory entry.
pub fn join(folder: &Path, name: &[u8]) -> PathBuf {
    let mut bytes = folder.as_os_str().as_bytes().to_vec();
    if !bytes.ends_with(b"/") {
        bytes.push(b'/');
    }
    bytes.extend_from_slice(name);
    PathBuf::from(OsString::from_vec(bytes))
}

/// `Path(path).as_uri()` for an absolute path: `urllib.parse.quote` with only
/// `/` safe, raw bytes for names that are not UTF-8.
pub fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"_.-~/".contains(&byte) {
            uri.push(byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

/// Python's `str.casefold()`, for the Grid's filter.
pub fn casefold(text: &str) -> String {
    caseless::default_case_fold_str(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uris_match_pathlib() {
        // Expected values printed by Python 3.14's Path.as_uri().
        let cases: &[(&[u8], &str)] = &[
            (b"/tmp/f/a b.png", "file:///tmp/f/a%20b.png"),
            (b"/tmp/f/100%#?.jpg", "file:///tmp/f/100%25%23%3F.jpg"),
            ("/tmp/f/日本語.png".as_bytes(), "file:///tmp/f/%E6%97%A5%E6%9C%AC%E8%AA%9E.png"),
            (b"/tmp/f/a\nline.png", "file:///tmp/f/a%0Aline.png"),
            (b"/tmp/f/q'$&;=+,@:!*()~.txt", "file:///tmp/f/q%27%24%26%3B%3D%2B%2C%40%3A%21%2A%28%29~.txt"),
            (b"/tmp/f/caf\xe9.jpg", "file:///tmp/f/caf%E9.jpg"),
        ];
        for (path, uri) in cases {
            assert_eq!(file_uri(Path::new(OsStr::from_bytes(path))), *uri);
        }
    }

    #[test]
    fn json_matches_python_dumps() {
        // Expected values printed by Python 3.14's json.dumps.
        let value = Json::Arr(vec![
            Json::str("/tmp/f/😀\u{7f}\"\\\t.png"),
            Json::Arr(vec![Json::Int(2049), Json::Int(12345), Json::Int(-5), Json::Int(10)]),
            Json::Int(256),
            Json::str("video-1"),
        ]);
        assert_eq!(value.dump(), r#"["/tmp/f/\ud83d\ude00\u007f\"\\\t.png", [2049, 12345, -5, 10], 256, "video-1"]"#);
        let bad = Json::Arr(vec![
            Json::Str(b"/tmp/f/caf\xe9.jpg".to_vec()),
            Json::Arr(vec![Json::Int(1), Json::Int(2), Json::Int(3), Json::Int(4)]),
            Json::Int(256),
            Json::Int(1),
        ]);
        assert_eq!(bad.dump(), r#"["/tmp/f/caf\udce9.jpg", [1, 2, 3, 4], 256, 1]"#);
        assert_eq!(py_float(41.55), "41.55");
        assert_eq!(py_float(3.0), "3.0");
        assert_eq!(py_float(0.1 * 3.0), "0.30000000000000004");
    }

    #[test]
    fn paths_normalize_like_pathlib() {
        let home = std::env::var_os("HOME").unwrap();
        assert_eq!(absolute(OsStr::new("/a//b/./c/")), Path::new("/a/b/c"));
        assert_eq!(absolute(OsStr::new("/a/../b")), Path::new("/a/../b"));
        assert_eq!(absolute(OsStr::new("/")), Path::new("/"));
        assert_eq!(absolute(OsStr::new("//x")), Path::new("//x"));
        assert_eq!(absolute(OsStr::new("~/Downloads")), Path::new(&home).join("Downloads"));
        assert_eq!(join(Path::new("/"), b"x"), Path::new("/x"));
        assert_eq!(join(Path::new("/a"), b"x"), Path::new("/a/x"));
    }

    #[test]
    fn names_order_by_code_point_with_surrogate_escapes() {
        assert_eq!(py_cmp(b"a", b"b"), Ordering::Less);
        assert_eq!(py_cmp("é".as_bytes(), b"z"), Ordering::Greater);
        // U+DCE9 (an escaped byte) sorts before U+E000 and after U+D7FF.
        assert_eq!(py_cmp(b"\xe9", "\u{e000}".as_bytes()), Ordering::Less);
        assert_eq!(py_cmp(b"\xe9", "\u{d7ff}".as_bytes()), Ordering::Greater);
        assert_eq!(casefold("Straße"), "strasse");
    }
}
