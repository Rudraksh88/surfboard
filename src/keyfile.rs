//! GLib's `GKeyFile` reader, without GLib (docs/gtk-free-host.md): the same
//! files load or fail to load, and the same values come back, as with
//! `g_key_file_load_from_file(…, G_KEY_FILE_NONE)` and its getters in GLib
//! 2.90 (gkeyfile.c). Read only; translations other than the locale's
//! languages are dropped at load, as GLib drops them.

use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The file could not be read or is not a key file.
    Parse,
    GroupNotFound,
    KeyNotFound,
    InvalidValue,
}

#[derive(Default, Debug)]
pub struct KeyFile {
    /// Groups in file order (a repeated group merges into the first).
    groups: Vec<(String, HashMap<String, Vec<u8>>)>,
}

impl KeyFile {
    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Self, Error> {
        let data = std::fs::read(path).map_err(|_| Error::Parse)?;
        Self::load_from_data(&data)
    }

    pub fn load_from_data(data: &[u8]) -> Result<Self, Error> {
        let languages = crate::xdg::language_names();
        let mut file = KeyFile::default();
        let mut current: Option<usize> = None;
        for line in data.split(|&byte| byte == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            let start = line.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(line.len());
            let line = &line[start..];
            if line.is_empty() || line[0] == b'#' {
                continue;
            }
            if is_group_line(line) {
                let end = line.iter().rposition(|&b| b == b']').unwrap();
                let name = &line[1..end];
                if !is_group_name(name) {
                    return Err(Error::Parse);
                }
                let name = String::from_utf8_lossy(name).into_owned();
                current = Some(match file.groups.iter().position(|(group, _)| *group == name) {
                    Some(index) => index,
                    None => {
                        file.groups.push((name, HashMap::new()));
                        file.groups.len() - 1
                    }
                });
                continue;
            }
            let Some(equal) = line.iter().position(|&b| b == b'=').filter(|&equal| equal > 0) else {
                return Err(Error::Parse);
            };
            let Some(group) = current else {
                return Err(Error::GroupNotFound);
            };
            let mut key_end = equal;
            while key_end > 0 && line[key_end - 1].is_ascii_whitespace() {
                key_end -= 1;
            }
            let key = &line[..key_end];
            if !is_key_name(key) {
                return Err(Error::Parse);
            }
            let mut value = &line[equal + 1..];
            while let [first, rest @ ..] = value {
                if !first.is_ascii_whitespace() {
                    break;
                }
                value = rest;
            }
            let key = String::from_utf8_lossy(key).into_owned();
            if group == 0 && key == "Encoding" && !value.eq_ignore_ascii_case(b"UTF-8") {
                return Err(Error::Parse);
            }
            if let Some(locale) = key_locale(&key) {
                if !languages.iter().any(|language| language.eq_ignore_ascii_case(locale)) {
                    continue;
                }
            }
            file.groups[group].1.insert(key, value.to_vec());
        }
        Ok(file)
    }

    /// `g_key_file_get_start_group`.
    pub fn start_group(&self) -> Option<&str> {
        self.groups.first().map(|(name, _)| name.as_str())
    }

    pub fn has_group(&self, group: &str) -> bool {
        self.groups.iter().any(|(name, _)| name == group)
    }

    fn raw(&self, group: &str, key: &str) -> Result<&[u8], Error> {
        let (_, keys) = self.groups.iter().find(|(name, _)| name == group).ok_or(Error::GroupNotFound)?;
        keys.get(key).map(Vec::as_slice).ok_or(Error::KeyNotFound)
    }

    /// `g_key_file_get_string`: escapes resolved; invalid UTF-8 or a bad
    /// escape is an invalid value.
    pub fn string(&self, group: &str, key: &str) -> Result<String, Error> {
        let raw = self.raw(group, key)?;
        let text = std::str::from_utf8(raw).map_err(|_| Error::InvalidValue)?;
        unescape(text)
    }

    /// `g_key_file_get_locale_string(…, NULL)`: the first of the locale's
    /// languages with a translation, else the untranslated value.
    pub fn locale_string(&self, group: &str, key: &str) -> Result<String, Error> {
        for language in crate::xdg::language_names() {
            if let Ok(value) = self.string(group, &format!("{key}[{language}]")) {
                return Ok(value);
            }
        }
        self.string(group, key)
    }

    /// `g_key_file_get_boolean`: `true`/`1`, `false`/`0`, trailing blanks
    /// allowed.
    pub fn boolean(&self, group: &str, key: &str) -> Result<bool, Error> {
        let raw = self.raw(group, key)?;
        let end = raw.iter().rposition(|b| !b.is_ascii_whitespace()).map_or(0, |i| i + 1);
        match &raw[..end] {
            b"true" | b"1" => Ok(true),
            b"false" | b"0" => Ok(false),
            _ => Err(Error::InvalidValue),
        }
    }

    /// `g_key_file_get_integer`: `strtol`, trailing blanks allowed.
    pub fn integer(&self, group: &str, key: &str) -> Result<i32, Error> {
        let raw = std::str::from_utf8(self.raw(group, key)?).map_err(|_| Error::InvalidValue)?;
        let trimmed = raw.trim_start_matches(|c: char| c.is_ascii_whitespace());
        let digits_end = trimmed
            .char_indices()
            .find(|&(i, c)| !(c.is_ascii_digit() || (i == 0 && (c == '-' || c == '+'))))
            .map_or(trimmed.len(), |(i, _)| i);
        let (number, rest) = trimmed.split_at(digits_end);
        if raw.is_empty() || !rest.chars().next().is_none_or(|c| c.is_ascii_whitespace()) {
            return Err(Error::InvalidValue);
        }
        number.parse::<i32>().map_err(|_| Error::InvalidValue)
    }
}

fn unescape(value: &str) -> Result<String, Error> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            _ => return Err(Error::InvalidValue),
        }
    }
    Ok(out)
}

/// `g_key_file_line_is_group`: `[…]`, blanks allowed after the `]`.
fn is_group_line(line: &[u8]) -> bool {
    if line.first() != Some(&b'[') {
        return false;
    }
    let Some(close) = line[1..].iter().position(|&b| b == b']').map(|i| i + 1) else {
        return false;
    };
    line[close + 1..].iter().all(|&b| b == b' ' || b == b'\t')
}

fn is_group_name(name: &[u8]) -> bool {
    !name.is_empty() && name.iter().all(|&b| b != b'[' && b != b']' && !b.is_ascii_control())
}

/// `g_key_file_is_key_name`: no `=`, `[`, `]` outside one trailing
/// `[locale]`, and no blank at either end.
fn is_key_name(key: &[u8]) -> bool {
    let end = key.iter().position(|&b| b == b'=' || b == b'[' || b == b']').unwrap_or(key.len());
    if end == 0 || key[0] == b' ' || key[end - 1] == b' ' {
        return false;
    }
    if end == key.len() {
        return true;
    }
    if key[end] != b'[' {
        return false;
    }
    let locale = &key[end + 1..];
    let Some(close) = locale.iter().position(|&b| !(b.is_ascii_alphanumeric() || b >= 0x80 || matches!(b, b'-' | b'_' | b'.' | b'@')))
    else {
        return false;
    };
    locale[close] == b']' && close + 1 == locale.len()
}

/// The `xx` of a `Key[xx]`.
fn key_locale(key: &str) -> Option<&str> {
    let open = key.find('[')?;
    key[open + 1..].strip_suffix(']')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values_as_glib_does() {
        let file = KeyFile::load_from_data(
            b"# c\n\n[Desktop Entry]\r\nName = Files\\sand\\tmore \nName[xx_YY]=dropped\nFlag=true  \nNum= 42 \nBad=\\q\nName=Files again\n[Other]  \nx=1\n[Desktop Entry]\nLate=yes\n",
        )
        .unwrap();
        assert_eq!(file.start_group(), Some("Desktop Entry"));
        assert_eq!(file.string("Desktop Entry", "Name").unwrap(), "Files again");
        assert_eq!(file.string("Desktop Entry", "Late").unwrap(), "yes");
        assert!(file.boolean("Desktop Entry", "Flag").unwrap());
        assert_eq!(file.integer("Desktop Entry", "Num"), Ok(42));
        assert_eq!(file.string("Desktop Entry", "Bad"), Err(Error::InvalidValue));
        assert_eq!(file.string("Desktop Entry", "Name[xx_YY]"), Err(Error::KeyNotFound));
        assert_eq!(file.string("Nope", "x"), Err(Error::GroupNotFound));
        assert_eq!(file.string("Other", "y"), Err(Error::KeyNotFound));
        let escaped = KeyFile::load_from_data(b"[g]\nk=a\\sb\\\\c \n").unwrap();
        assert_eq!(escaped.string("g", "k").unwrap(), "a b\\c ");
    }

    #[test]
    fn malformed_files_fail_to_load() {
        assert_eq!(KeyFile::load_from_data(b"k=v\n").unwrap_err(), Error::GroupNotFound);
        assert!(KeyFile::load_from_data(b"[g]\njust text\n").is_err());
        assert!(KeyFile::load_from_data(b"[g]\n=v\n").is_err());
        assert!(KeyFile::load_from_data(b"[g]x\n").is_err());
        assert!(KeyFile::load_from_data(b"[g]\nk[a]b=v\n").is_err());
        assert!(KeyFile::load_from_data(b"[g]\nEncoding=Latin1\n").is_err());
        assert!(KeyFile::load_from_data(b"[g]\nName[de_DE@euro]=v\n").is_ok());
    }
}
