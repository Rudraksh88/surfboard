//! Python's `mimetypes.guess_type(name)`, which the adapter used to classify
//! files: Python's built-in table (`mime_defaults.rs`) and the adapter's own
//! additions, overridden by the system's `mime.types` files, then its suffix,
//! encoding and case rules. Only the major type steers anything (previews for
//! image and video, the video frame, the fallback icon); names and icons come
//! from shared-mime-info.

use std::collections::HashMap;

use crate::mime_defaults::{ENCODINGS, SUFFIXES, TYPES};

/// The files Python's `mimetypes.init()` reads, later ones winning.
const KNOWN_FILES: &[&str] = &[
    "/etc/mime.types",
    "/etc/httpd/mime.types",
    "/etc/httpd/conf/mime.types",
    "/etc/apache/mime.types",
    "/etc/apache2/mime.types",
    "/usr/local/etc/httpd/conf/mime.types",
    "/usr/local/lib/netscape/mime.types",
    "/usr/local/etc/httpd/conf/mime.types",
    "/usr/local/etc/mime.types",
];

/// Types Python's table lacks, so these files get previews (user,
/// 2026-09-29), with shared-mime-info's names.
const ADDED: &[(&str, &str)] = &[(".icns", "image/x-icns")];

/// `urllib.parse.uses_params`: schemes whose paths lose a `;params` suffix.
const USES_PARAMS: &[&str] = &[
    "", "ftp", "hdl", "prospero", "http", "imap", "https", "shttp", "rtsp", "rtsps", "rtspu", "sip",
    "sips", "mms", "sftp", "tel",
];

pub struct Types {
    types: HashMap<String, String>,
}

impl Types {
    /// The built-in table overridden by whichever system files exist.
    pub fn system() -> Self {
        let mut types = Self::builtin();
        types.add_own();
        for file in KNOWN_FILES {
            if let Ok(text) = std::fs::read(file) {
                types.read(&String::from_utf8_lossy(&text));
            }
        }
        types
    }

    pub fn builtin() -> Self {
        let types = TYPES.iter().map(|(ext, t)| (ext.to_string(), t.to_string())).collect();
        Types { types }
    }

    fn add_own(&mut self) {
        self.types.extend(ADDED.iter().map(|(ext, t)| (ext.to_string(), t.to_string())));
    }

    /// `MimeTypes.readfp`: `type ext ext ...`, `#` starting a comment word.
    pub fn read(&mut self, text: &str) {
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().take_while(|w| !w.starts_with('#')).collect();
            if let Some((kind, suffixes)) = words.split_first() {
                for suffix in suffixes {
                    self.types.insert(format!(".{suffix}"), kind.to_string());
                }
            }
        }
    }

    /// `mimetypes.guess_type(name)[0]` for a bare file name.
    pub fn guess(&self, name: &str) -> Option<String> {
        match url_scheme(name) {
            Some((scheme, path)) if scheme.len() > 1 => {
                if scheme == "data" {
                    return data_type(&path);
                }
                self.guess_file(&path)
            }
            _ => self.guess_file(name),
        }
    }

    fn guess_file(&self, path: &str) -> Option<String> {
        let (mut base, mut ext) = splitext(path);
        while let Some((_, replacement)) = SUFFIXES.iter().find(|(s, _)| *s == ext.to_lowercase()) {
            let joined = format!("{base}{replacement}");
            (base, ext) = splitext(&joined);
        }
        // Encoding suffixes are case sensitive; type suffixes are not.
        if ENCODINGS.contains(&ext.as_str()) {
            (_, ext) = splitext(&base);
        }
        self.types.get(&ext.to_lowercase()).cloned()
    }
}

/// `posixpath.splitext`: the last dot after the last slash, unless everything
/// before it in the name is dots.
fn splitext(path: &str) -> (String, String) {
    let slash = path.rfind('/').map_or(0, |i| i + 1);
    if let Some(dot) = path.rfind('.').filter(|&dot| dot >= slash) {
        if path[slash..dot].chars().any(|c| c != '.') {
            return (path[..dot].to_string(), path[dot..].to_string());
        }
    }
    (path.to_string(), String::new())
}

/// `urllib.parse.urlparse(name)`'s scheme and path, for names like `a:b.png`.
fn url_scheme(name: &str) -> Option<(String, String)> {
    let url: String = name
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();
    let colon = url.find(':')?;
    let scheme = &url[..colon];
    let first = scheme.chars().next()?;
    if !first.is_ascii_alphabetic()
        || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    {
        return None;
    }
    let scheme = scheme.to_ascii_lowercase();
    let mut path = url[colon + 1..].to_string();
    if let Some(hash) = path.find('#') {
        path.truncate(hash);
    }
    if let Some(question) = path.find('?') {
        path.truncate(question);
    }
    if USES_PARAMS.contains(&scheme.as_str()) {
        let start = path.rfind('/').unwrap_or(0);
        if let Some(semicolon) = path[start..].find(';') {
            path.truncate(start + semicolon);
        }
    }
    Some((scheme, path))
}

/// A `data:` URL's media type, as `mimetypes` reads it.
fn data_type(url: &str) -> Option<String> {
    let comma = url.find(',')?;
    let end = url[..comma].find(';').unwrap_or(comma);
    let kind = &url[..end];
    Some(if kind.contains('=') || !kind.contains('/') { "text/plain".into() } else { kind.into() })
}

/// The adapter's coarse icon name, a fallback for the theme's own.
pub fn icon(directory: bool, mime: &str) -> &'static str {
    if directory {
        return "folder";
    }
    match mime.split('/').next().unwrap_or("") {
        "image" => "image-x-generic",
        "video" => "video-x-generic",
        "audio" => "audio-x-generic",
        "text" => "text-x-generic",
        _ if mime == "application/pdf" => "application-pdf",
        _ => "application-x-generic",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_match_python() {
        // Expected values from Python 3.14's mimetypes with only its built-in table.
        let types = Types::builtin();
        let cases: &[(&str, Option<&str>)] = &[
            ("photo.JPG", Some("image/jpeg")),
            ("clip.mp4", Some("video/mp4")),
            ("archive.tar.gz", Some("application/x-tar")),
            ("backup.tgz", Some("application/x-tar")),
            ("notes.TXT.gz", Some("text/plain")),
            ("notes.txt.GZ", Some("application/gzip")),
            (".bashrc", None),
            ("..png", None),
            ("a..png", Some("image/png")),
            ("noext", None),
            ("x:y.png", Some("image/png")),
            ("C:photo.png", Some("image/png")),
            ("12:30 meeting.mp4", Some("video/mp4")),
            ("shot:1?.png", None),
            ("http:photo;v=1.png", None),
            ("data:image,png", Some("text/plain")),
            ("data:image/png;x,1", Some("image/png")),
            (" ftp:a;b.png", None),
            ("clip.ts", None),
        ];
        for (name, expected) in cases {
            assert_eq!(types.guess(name).as_deref(), *expected, "{name}");
        }
    }

    #[test]
    fn system_files_override_the_builtin_table() {
        let mut types = Types::builtin();
        types.read("# comment\nvideo/mp2t ts m2t # trailing\n\nimage/x-custom CUS\n");
        assert_eq!(types.guess("clip.ts").as_deref(), Some("video/mp2t"));
        // Keys keep the file's case; lookups are lowercased, so this never matches.
        assert_eq!(types.guess("a.CUS"), None);
        // The adapter's own types; a system file may still override them.
        assert_eq!(types.guess("App.icns"), None);
        types.add_own();
        assert_eq!(types.guess("App.ICNS").as_deref(), Some("image/x-icns"));
        types.read("image/icns icns\n");
        assert_eq!(types.guess("App.icns").as_deref(), Some("image/icns"));
        assert_eq!(icon(false, "application/pdf"), "application-pdf");
        assert_eq!(icon(true, "inode/directory"), "folder");
        assert_eq!(icon(false, "font/ttf"), "application-x-generic");
    }
}
