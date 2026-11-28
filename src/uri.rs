//! Paths and URIs as GIO's `GFile` spells them, without GIO
//! (docs/gtk-free-host.md): `g_filename_to_uri`, `g_filename_from_uri`,
//! `g_canonicalize_filename`, and the local and "dummy" files the default
//! local VFS hands out (no GVfs: every non-`file:` URI is kept as written).
//! Ported from GLib 2.90 (gconvert.c, glocalfile.c, glocalvfs.c,
//! gdummyfile.c, gfile.c).

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// gconvert.c's `acceptable` table, ASCII 32..128.
const ACCEPTABLE: [u8; 96] = [
    0x00, 0x3F, 0x20, 0x20, 0x28, 0x00, 0x2C, 0x3F, 0x3F, 0x3F, 0x3F, 0x2A, 0x28, 0x3F, 0x3F, 0x1C, //
    0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x38, 0x20, 0x20, 0x2C, 0x20, 0x20, //
    0x38, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, //
    0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x20, 0x20, 0x20, 0x20, 0x3F, //
    0x20, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, //
    0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x20, 0x20, 0x20, 0x3F, 0x20, //
];
/// `UNSAFE_PATH`: allows `/ & = : @ + $ ,` besides the unreserved marks.
const UNSAFE_PATH: u8 = 0x8;
const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// `g_escape_uri_string(path, UNSAFE_PATH)`.
fn escape_path(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &byte in bytes {
        if (32..128).contains(&byte) && ACCEPTABLE[(byte - 32) as usize] & UNSAFE_PATH != 0 {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 15) as usize] as char);
        }
    }
    out
}

/// `g_filename_to_uri(path, NULL)`: absolute paths only.
pub fn filename_to_uri(path: &Path) -> Option<String> {
    let bytes = path.as_os_str().as_bytes();
    bytes.starts_with(b"/").then(|| format!("file://{}", escape_path(bytes)))
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// `%XX` decoding; None for a short or non-hex escape, an escaped NUL or an
/// escaped character in `illegal` (gconvert.c / gdummyfile.c `unescape`).
fn unescape(escaped: &[u8], illegal: &[u8], ascii_must_not_be_escaped: bool) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(escaped.len());
    let mut i = 0;
    while i < escaped.len() {
        let mut byte = escaped[i];
        if byte == b'%' {
            if i + 3 > escaped.len() {
                return None;
            }
            byte = hex_value(escaped[i + 1])? << 4 | hex_value(escaped[i + 2])?;
            if byte == 0 || (ascii_must_not_be_escaped && byte <= 0x7F) || illegal.contains(&byte) {
                return None;
            }
            i += 2;
        }
        out.push(byte);
        i += 1;
    }
    Some(out)
}

fn has_case_prefix(text: &[u8], prefix: &[u8]) -> bool {
    text.len() >= prefix.len() && text[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// gconvert.c `hostname_validate`.
fn hostname_valid(host: &[u8]) -> bool {
    if host.is_empty() {
        return true;
    }
    let alnum = |c: Option<&u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    let mut i = 0;
    let mut no_domain = true;
    loop {
        let first = host.get(i);
        if !alnum(first) {
            return false;
        }
        let first = *first.unwrap();
        let mut last = first;
        i += 1;
        while alnum(host.get(i)) || host.get(i) == Some(&b'-') {
            last = host[i];
            i += 1;
        }
        if last == b'-' {
            return false;
        }
        match host.get(i) {
            None => return no_domain || first.is_ascii_alphanumeric(),
            Some(b'.') if i + 1 == host.len() => return no_domain || first.is_ascii_alphanumeric(),
            Some(b'.') => {
                no_domain = false;
                i += 1;
            }
            Some(_) => return false,
        }
    }
}

/// `g_filename_from_uri`: the path of a `file:` URI (any host), query and
/// fragment dropped.
pub fn filename_from_uri(uri: &str) -> Option<PathBuf> {
    let bytes = uri.as_bytes();
    if !has_case_prefix(bytes, b"file:/") {
        return None;
    }
    let mut rest = &bytes[5..];
    if let Some(end) = rest.iter().position(|&b| b == b'?') {
        rest = &rest[..end];
    }
    if let Some(end) = rest.iter().position(|&b| b == b'#') {
        rest = &rest[..end];
    }
    if rest.starts_with(b"///") {
        rest = &rest[2..];
    } else if rest.starts_with(b"//") {
        let after = &rest[2..];
        let slash = after.iter().position(|&b| b == b'/')?;
        let host = unescape(&after[..slash], b"", true)?;
        if !hostname_valid(&host) {
            return None;
        }
        rest = &after[slash..];
    }
    let path = unescape(rest, b"/", false)?;
    Some(PathBuf::from(OsStr::from_bytes(&path)))
}

/// `g_canonicalize_filename(path, NULL)`: absolute (against the working
/// directory), `.` and `..` resolved lexically, separators collapsed (a
/// leading `//` kept, as POSIX allows), no trailing slash.
pub fn canonicalize_filename(path: &Path) -> PathBuf {
    let bytes = path.as_os_str().as_bytes();
    let absolute: Vec<u8> = if bytes.starts_with(b"/") {
        bytes.to_vec()
    } else {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        let mut joined = cwd.as_os_str().as_bytes().to_vec();
        joined.push(b'/');
        joined.extend_from_slice(bytes);
        joined
    };
    let leading = absolute.iter().take_while(|&&b| b == b'/').count();
    let root: &[u8] = if leading == 2 { b"//" } else { b"/" };
    let mut parts: Vec<&[u8]> = Vec::new();
    for part in absolute.split(|&b| b == b'/') {
        match part {
            b"" | b"." => {}
            b".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    let mut out = root.to_vec();
    out.extend_from_slice(&parts.join(&b'/'));
    PathBuf::from(OsStr::from_bytes(&out))
}

/// `g_path_get_basename`.
pub fn path_basename(path: &[u8]) -> Vec<u8> {
    if path.is_empty() {
        return b".".to_vec();
    }
    let trimmed = {
        let end = path.iter().rposition(|&b| b != b'/');
        match end {
            None => return b"/".to_vec(),
            Some(end) => &path[..=end],
        }
    };
    let start = trimmed.iter().rposition(|&b| b == b'/').map_or(0, |slash| slash + 1);
    trimmed[start..].to_vec()
}

/// A `GFile` from GIO's local VFS: a local path, or any other URI kept as
/// written (`GDummyFile`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum File {
    Local(PathBuf),
    Dummy { uri: String, scheme: Option<String>, path: Option<Vec<u8>> },
}

impl File {
    /// `g_file_new_for_path`.
    pub fn for_path(path: impl AsRef<Path>) -> Self {
        File::Local(canonicalize_filename(path.as_ref()))
    }

    /// `g_file_new_for_uri`.
    pub fn for_uri(uri: &str) -> Self {
        match filename_from_uri(uri) {
            Some(path) => File::for_path(path),
            None => {
                let (scheme, path) = decode_uri(uri).unzip();
                File::Dummy { uri: uri.to_string(), scheme, path }
            }
        }
    }

    /// `g_file_new_for_commandline_arg`: an absolute path, a URI (a valid
    /// scheme then `:`), else a path relative to the working directory.
    pub fn for_commandline_arg(arg: &str) -> Self {
        if arg.starts_with('/') {
            return File::for_path(arg);
        }
        if has_valid_scheme(arg) {
            return File::for_uri(arg);
        }
        File::for_path(arg)
    }

    pub fn uri(&self) -> String {
        match self {
            File::Local(path) => filename_to_uri(path).unwrap_or_default(),
            File::Dummy { uri, .. } => uri.clone(),
        }
    }

    pub fn path(&self) -> Option<PathBuf> {
        match self {
            File::Local(path) => Some(path.clone()),
            File::Dummy { .. } => None,
        }
    }

    pub fn basename(&self) -> Option<PathBuf> {
        let bytes = match self {
            File::Local(path) => path_basename(path.as_os_str().as_bytes()),
            File::Dummy { path, .. } => path_basename(path.as_deref()?),
        };
        Some(PathBuf::from(OsStr::from_bytes(&bytes)))
    }

    pub fn uri_scheme(&self) -> Option<String> {
        match self {
            File::Local(_) => Some("file".to_string()),
            File::Dummy { scheme, .. } => scheme.clone(),
        }
    }

    /// `g_file_get_parse_name`: a displayable local path as itself, else
    /// the URI.
    pub fn parse_name(&self) -> String {
        match self {
            File::Local(path) => match path.to_str() {
                Some(text) if !text.chars().any(|c| c.is_control()) => text.to_string(),
                _ => self.uri(),
            },
            File::Dummy { uri, .. } => uri.clone(),
        }
    }
}

/// gfile.c `has_valid_scheme`.
fn has_valid_scheme(text: &str) -> bool {
    let bytes = text.as_bytes();
    if !bytes.first().is_some_and(u8::is_ascii_alphabetic) {
        return false;
    }
    let end = bytes[1..]
        .iter()
        .position(|&b| !(b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.')))
        .map(|i| i + 1);
    end.is_some_and(|end| bytes[end] == b':')
}

/// gdummyfile.c `_g_decode_uri`: the lower-case scheme and the unescaped
/// path, or None for a URI it cannot decode.
fn decode_uri(uri: &str) -> Option<(String, Vec<u8>)> {
    let bytes = uri.as_bytes();
    if !bytes.first().is_some_and(u8::is_ascii_alphabetic) {
        return None;
    }
    let colon = bytes.iter().position(|&b| b == b':')?;
    if !bytes[..colon].iter().all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.')) {
        return None;
    }
    let scheme = String::from_utf8_lossy(&bytes[..colon]).to_ascii_lowercase();
    let hier = &bytes[colon + 1..];
    let hier_end = match hier.iter().position(|&b| b == b'?') {
        Some(query) => query,
        None => hier.iter().position(|&b| b == b'#').unwrap_or(hier.len()),
    };
    let mut hier = &hier[..hier_end];
    if hier.starts_with(b"//") {
        let authority = &hier[2..];
        let end = authority.iter().position(|&b| b == b'/').unwrap_or(authority.len());
        if let Some(at) = authority[..end].iter().position(|&b| b == b'@') {
            unescape(&authority[..at], b"", false)?;
        }
        hier = &authority[end..];
    }
    let path = unescape(hier, b"/", false)?;
    Some((scheme, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_escape_as_glib_does() {
        assert_eq!(
            filename_to_uri(Path::new("/home/u/an icon (1)&b=c:d@e+f$g,h;i#j?k%l~m'n!o*p")).unwrap(),
            "file:///home/u/an%20icon%20(1)&b=c:d@e+f$g,h%3Bi%23j%3Fk%25l~m'n!o*p"
        );
        assert_eq!(filename_to_uri(Path::new("/tmp/ä")).unwrap(), "file:///tmp/%C3%A4");
        assert_eq!(filename_to_uri(Path::new("relative")), None);
    }

    #[test]
    fn file_uris_round_trip_and_bad_ones_fail() {
        let path = Path::new("/home/u/D&D/ä b#c");
        assert_eq!(filename_from_uri(&filename_to_uri(path).unwrap()).unwrap(), path);
        assert_eq!(filename_from_uri("file:///a/b?q#f").unwrap(), Path::new("/a/b"));
        assert_eq!(filename_from_uri("FILE://localhost/a%20b").unwrap(), Path::new("/a b"));
        assert_eq!(filename_from_uri("file:///a%2Fb"), None, "escaped slashes are refused");
        assert_eq!(filename_from_uri("file:///a%2"), None);
        assert_eq!(filename_from_uri("file://bad_host/a"), None);
        assert_eq!(filename_from_uri("https://x/a"), None);
    }

    #[test]
    fn filenames_canonicalize_lexically() {
        assert_eq!(canonicalize_filename(Path::new("/a//b/./c/../d/")), Path::new("/a/b/d"));
        assert_eq!(canonicalize_filename(Path::new("/../..")), Path::new("/"));
        assert_eq!(canonicalize_filename(Path::new("//net/x")), Path::new("//net/x"));
        assert_eq!(canonicalize_filename(Path::new("///x")), Path::new("/x"));
        let cwd = std::env::current_dir().unwrap();
        assert_eq!(canonicalize_filename(Path::new("rel")), cwd.join("rel"));
    }

    #[test]
    fn files_behave_like_gio_local_and_dummy_files() {
        let file = File::for_commandline_arg("file:///tmp/a%20b/");
        assert_eq!(file.path().unwrap(), Path::new("/tmp/a b"));
        assert_eq!(file.uri(), "file:///tmp/a%20b");
        assert_eq!(file.basename().unwrap(), Path::new("a b"));
        let remote = File::for_commandline_arg("smb://nas/Share%20One/x.txt");
        assert_eq!(remote.uri(), "smb://nas/Share%20One/x.txt");
        assert_eq!(remote.path(), None);
        assert_eq!(remote.basename().unwrap(), Path::new("x.txt"));
        assert_eq!(remote.uri_scheme().as_deref(), Some("smb"));
        assert_eq!(File::for_uri("https://example.com").basename().unwrap(), Path::new("."));
        assert_eq!(File::for_uri("https://example.com/").basename().unwrap(), Path::new("/"));
        assert_eq!(File::for_uri("not a uri").basename(), None);
        assert_eq!(path_basename(b"/a/b//"), b"b");
        assert!(matches!(File::for_commandline_arg("x:y"), File::Dummy { .. }));
        assert!(matches!(File::for_commandline_arg("./x:y"), File::Local(_)));
    }
}
