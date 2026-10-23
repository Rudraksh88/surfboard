//! Desktop entry files (`*.desktop`) shown as what a click on them does. KIO
//! decides by the `[Desktop Entry]` group (OpenUrlJob::handleDesktopFiles):
//! an application with a command runs, a link opens its URL, anything else
//! opens as text. The adapter reads the same keys the way KConfig does, so the
//! name and icon match what KService shows for the app a click starts: the
//! value for the UI locale first (language_TERRITORY over language, otherwise
//! the last one written), then the plain one; escapes undone.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::CString;
use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Larger files are not read; they stay plain files.
const MAX_BYTES: u64 = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Application,
    /// An application whose `TryExec` program is not found: KService marks
    /// it invalid, and a click explains instead of launching.
    NotInstalled,
    /// A `Type=Link` entry to an http(s) URL.
    WebLink,
    Link,
}

impl Kind {
    /// The `app` field the UI tells launchers apart by.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Application => "application",
            Kind::NotInstalled => "not-installed",
            Kind::WebLink | Kind::Link => "link",
        }
    }

    /// The Grid's kind line, and what Sort by Kind ranks the entry by.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Application => "Application",
            Kind::NotInstalled => "Not installed",
            Kind::WebLink => "Web link",
            Kind::Link => "Link",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    /// `Name` in the UI locale; without one, the file name up to its last
    /// dot, as KService makes one up.
    pub name: String,
    /// A theme icon name or an absolute path, as written.
    pub icon: String,
    /// The program an application's `TryExec` names, empty without one.
    pub try_exec: String,
}

/// `QStandardPaths::findExecutable`, which `KDesktopFile::tryExec` asks: an
/// absolute path must be an executable file; any other name is looked up in
/// each `PATH` directory. Answers are kept for one selection, since launchers
/// often share a program.
pub struct Programs {
    path: Vec<PathBuf>,
    found: RefCell<HashMap<String, bool>>,
}

impl Programs {
    pub fn system() -> Self {
        Self::with_path(std::env::var_os("PATH").unwrap_or_default().as_bytes())
    }

    fn with_path(path: &[u8]) -> Self {
        let path = path
            .split(|&b| b == b':')
            .filter(|dir| !dir.is_empty())
            .map(|dir| PathBuf::from(std::ffi::OsStr::from_bytes(dir)))
            .collect();
        Programs { path, found: RefCell::default() }
    }

    pub fn found(&self, program: &str) -> bool {
        if let Some(&found) = self.found.borrow().get(program) {
            return found;
        }
        let found = if program.starts_with('/') {
            executable(Path::new(program))
        } else {
            self.path.iter().any(|dir| executable(&dir.join(program)))
        };
        self.found.borrow_mut().insert(program.to_string(), found);
        found
    }
}

/// An executable file (a directory with the execute bit is not one), as
/// QFileInfo checks.
fn executable(path: &Path) -> bool {
    let Ok(name) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: a NUL-terminated path.
    path.is_file() && unsafe { libc::access(name.as_ptr(), libc::X_OK) } == 0
}

/// shared-mime-info's `application/x-desktop` globs, `*.desktop` and
/// `*.kdelnk` in any case: by name only, as the Grid's kind label matches.
pub fn named(name: &[u8]) -> bool {
    let ends = |suffix: &[u8]| {
        name.len() >= suffix.len() && name[name.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
    };
    ends(b".desktop") || ends(b".kdelnk")
}

/// KConfig's locale for localized keys: `QLocale().name()` ("en_US") and its
/// language ("en").
pub struct Locale {
    name: String,
    language: String,
}

impl Locale {
    pub fn system() -> Self {
        Self::from_env(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
    }

    /// Qt's QSystemLocale::fallbackLocale(): `LC_ALL`, else `LC_MESSAGES`,
    /// else `LANG`, unless the first `LANGUAGE` entry contradicts it. Qt fills
    /// in a likely territory for a bare language ("de" reads "de_DE"); this
    /// keeps the language alone.
    fn from_env(env: impl Fn(&str) -> Option<String>) -> Self {
        let lang = env("LC_ALL").or_else(|| env("LC_MESSAGES")).or_else(|| env("LANG")).unwrap_or_default();
        let mut name = tag(&lang);
        if name != "C" {
            let first = env("LANGUAGE").map(|list| tag(list.split(':').next().unwrap_or("")));
            if let Some(first) = first.filter(|first| first != "C" && contradicts(first, &name)) {
                name = first;
            }
        }
        let language = name.split('_').next().unwrap_or("").to_string();
        Locale { name, language }
    }

    fn accepts(&self, locale: &[u8]) -> bool {
        // KConfig: "C" counts as en_US.
        locale.is_empty()
            || locale == self.name.as_bytes()
            || locale == self.language.as_bytes()
            || (locale[0] == b'C' && self.name == "en_US")
    }
}

/// A POSIX locale name as QLocale names it: no codeset or modifier, "C" for
/// none.
fn tag(text: &str) -> String {
    let tag = text.split(['.', '@']).next().unwrap_or("").replace('-', "_");
    if tag.is_empty() || tag == "POSIX" {
        return "C".into();
    }
    tag
}

/// Another language, or another territory where both name one.
fn contradicts(maybe: &str, known: &str) -> bool {
    let (language, territory) = maybe.split_once('_').unwrap_or((maybe, ""));
    let (known_language, known_territory) = known.split_once('_').unwrap_or((known, ""));
    language != known_language || (!territory.is_empty() && !known_territory.is_empty() && territory != known_territory)
}

/// What KIO does with the regular file `name` of `size` bytes in `folder`,
/// or None when it opens as text (or cannot be read). Opened relative to the
/// folder, as the scan stats, and read in one call: three syscalls a launcher.
pub fn read(folder: &File, name: &[u8], size: u64, locale: &Locale, programs: &Programs) -> Option<Entry> {
    if size > MAX_BYTES {
        return None;
    }
    let path = CString::new(name).ok()?;
    // Non-blocking in case it was swapped for a FIFO since its stat.
    let flags = libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOCTTY | libc::O_NONBLOCK;
    // SAFETY: a valid descriptor and NUL-terminated name; the File owns the result.
    let fd = unsafe { libc::openat(folder.as_raw_fd(), path.as_ptr(), flags) };
    if fd < 0 {
        return None;
    }
    let mut file = unsafe { File::from_raw_fd(fd) };
    // One byte over the stat's size shows a file that grew: then read on.
    let mut text = vec![0; size as usize + 1];
    let read = file.read(&mut text).ok()?;
    text.truncate(read);
    if read > size as usize {
        file.take(MAX_BYTES).read_to_end(&mut text).ok()?;
    }
    let mut entry = parse(&text, name, locale)?;
    if entry.kind == Kind::Application && !entry.try_exec.is_empty() && !programs.found(&entry.try_exec) {
        entry.kind = Kind::NotInstalled;
    }
    Some(entry)
}

/// The keys read, in the order `parse` unpacks them.
const KEYS: [&[u8]; 7] = [b"Type", b"Name", b"Icon", b"Exec", b"URL", b"Hidden", b"TryExec"];

/// One key: its plain value and the best localized one so far.
#[derive(Default)]
struct Value<'a> {
    plain: Option<&'a [u8]>,
    /// The value and whether its locale names a territory.
    localized: Option<(&'a [u8], bool)>,
}

impl<'a> Value<'a> {
    fn set(&mut self, value: &'a [u8], locale: Option<&[u8]>) {
        let Some(locale) = locale else {
            self.plain = Some(value);
            return;
        };
        let territory = locale.contains(&b'_');
        // KEntryMap: lang_COUNTRY beats lang whatever the order.
        if !matches!(self.localized, Some((_, true))) || territory {
            self.localized = Some((value, territory));
        }
    }

    fn get(&self) -> String {
        self.localized.map(|(value, _)| value).or(self.plain).map(unescape).unwrap_or_default()
    }
}

pub fn parse(text: &[u8], file_name: &[u8], locale: &Locale) -> Option<Entry> {
    let mut values: [Value; 7] = std::array::from_fn(|_| Value::default());
    let mut in_entry = false;
    'lines: for line in text.split(|&b| b == b'\n') {
        let line = line.trim_ascii();
        if line.is_empty() || line[0] == b'#' {
            continue;
        }
        if line[0] == b'[' {
            // The action groups after it hold most of a file's translations.
            // (KConfig would merge a repeated `[Desktop Entry]`; files keep one.)
            if in_entry {
                break;
            }
            in_entry = line == b"[Desktop Entry]";
            continue;
        }
        // Most lines translate keys not read here (GenericName, Comment,
        // Keywords): their first letter rules them out.
        if !in_entry || !KEYS.iter().any(|key| key[0] == line[0]) {
            continue;
        }
        let Some(eq) = line.iter().position(|&b| b == b'=') else {
            continue;
        };
        let (mut key, value) = (line[..eq].trim_ascii_end(), line[eq + 1..].trim_ascii());
        let base = key.iter().position(|&b| b == b'[').map_or(key, |open| &key[..open]);
        let Some(slot) = KEYS.iter().position(|k| *k == base) else {
            continue;
        };
        // `Key[locale]`, possibly with KConfig options (`[$e]`) after it.
        let mut localized = None;
        while let Some(open) = key.iter().rposition(|&b| b == b'[') {
            let Some(close) = key[open..].iter().position(|&b| b == b']') else {
                continue 'lines;
            };
            let inside = &key[open + 1..open + close];
            if inside.first() == Some(&b'$') {
                if inside.contains(&b'd') {
                    continue 'lines;
                }
            } else if localized.replace(inside).is_some() {
                continue 'lines;
            }
            key = &key[..open];
        }
        if localized.is_some_and(|l| !locale.accepts(l)) {
            continue;
        }
        values[slot].set(value, localized);
    }
    let [kind, name, icon, exec, url, hidden, try_exec] = values;
    let kind = match kind.get().as_str() {
        // KService refuses a hidden entry and KIO then opens it as text.
        "Application" if !exec.get().is_empty() && !truthy(&hidden.get()) => Kind::Application,
        "Link" => {
            let url = url.get();
            let scheme = url.split_once(':').map_or("", |(scheme, _)| scheme);
            match scheme.to_ascii_lowercase().as_str() {
                _ if url.is_empty() => return None,
                "http" | "https" => Kind::WebLink,
                _ => Kind::Link,
            }
        }
        _ => return None,
    };
    let mut name = name.get();
    if name.is_empty() {
        let stem = file_name.iter().rposition(|&b| b == b'.').map_or(file_name, |dot| &file_name[..dot]);
        name = String::from_utf8_lossy(stem).into_owned();
    }
    // KDesktopFile reads TryExec plainly (not as a path entry: no ~ or $HOME).
    let try_exec = if kind == Kind::Application { try_exec.get() } else { String::new() };
    Some(Entry { kind, name, icon: icon.get(), try_exec })
}

/// KConfig's bool: anything but false, no, off or 0 (any case) when set.
fn truthy(value: &str) -> bool {
    !value.is_empty() && !["false", "no", "off", "0"].iter().any(|no| value.eq_ignore_ascii_case(no))
}

/// KConfig's escapes: `\s \t \n \r \\` and `\xNN`; `\;` and `\,` stay as
/// written (they separate list items).
fn unescape(value: &[u8]) -> String {
    if !value.contains(&b'\\') {
        return String::from_utf8_lossy(value).into_owned();
    }
    let mut out = Vec::with_capacity(value.len());
    let mut bytes = value.iter().copied();
    while let Some(byte) = bytes.next() {
        if byte != b'\\' {
            out.push(byte);
            continue;
        }
        match bytes.next() {
            Some(b's') => out.push(b' '),
            Some(b't') => out.push(b'\t'),
            Some(b'n') => out.push(b'\n'),
            Some(b'r') => out.push(b'\r'),
            Some(b'\\') => out.push(b'\\'),
            Some(b'x') => {
                let hex: Vec<u8> = bytes.by_ref().take(2).collect();
                match std::str::from_utf8(&hex).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(decoded) if hex.len() == 2 => out.push(decoded),
                    _ => out.push(b'x'),
                }
            }
            Some(other) => out.extend([b'\\', other]),
            None => out.push(b'\\'),
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locale(lang: &str) -> Locale {
        Locale::from_env(|name| (name == "LANG").then(|| lang.to_string()))
    }

    fn entry(text: &str) -> Option<Entry> {
        parse(text.as_bytes(), b"org.example.App.desktop", &locale("en_US.UTF-8"))
    }

    #[test]
    fn applications_links_and_plain_files() {
        let app = entry("[Desktop Entry]\nType=Application\nName=Files\nIcon=system-file-manager\nExec=files %U\n");
        assert_eq!(
            app,
            Some(Entry {
                kind: Kind::Application,
                name: "Files".into(),
                icon: "system-file-manager".into(),
                try_exec: String::new()
            })
        );
        let web = entry("[Desktop Entry]\nType=Link\nName=Docs\nURL=HTTPS://example.org\n").unwrap();
        assert_eq!((web.kind, web.kind.label(), web.kind.id()), (Kind::WebLink, "Web link", "link"));
        assert_eq!(entry("[Desktop Entry]\nType=Link\nURL=/home/me/notes\n").unwrap().kind, Kind::Link);
        // No command, hidden, no URL, no or another type: KIO opens them as text.
        for text in [
            "[Desktop Entry]\nType=Application\nName=X\n",
            "[Desktop Entry]\nType=Application\nName=X\nExec=x\nHidden=true\n",
            "[Desktop Entry]\nType=Link\nName=X\nURL=\n",
            "[Desktop Entry]\nName=X\nExec=x\n",
            "[Desktop Entry]\nType=Service\nName=X\nExec=x\n",
            "[Desktop Entry]\nType=Directory\nName=X\n",
            "[Other]\nType=Application\nExec=x\n",
            "\u{0}\u{1}binary",
        ] {
            assert_eq!(entry(text), None, "{text:?}");
        }
        assert!(entry("[Desktop Entry]\nType=Application\nExec=x\nHidden=False\n").is_some());
    }

    #[test]
    fn names_in_the_ui_locale_like_kconfig() {
        let text = "[Desktop Entry]\nType=Application\nExec=x\nName[en_US]=US\nName[en]=English\nName=Plain\n\
                    Name[de]=Deutsch\n[Desktop Action new]\nName=New Window\n";
        let name = |lang: &str| parse(text.as_bytes(), b"a.desktop", &locale(lang)).unwrap().name;
        // The territory's value beats the language's, written before or after.
        assert_eq!(name("en_US.UTF-8"), "US");
        assert_eq!(name("en_GB.UTF-8"), "English");
        assert_eq!(name("de_DE.UTF-8"), "Deutsch");
        assert_eq!(name("fr_FR.UTF-8"), "Plain");
        // KConfig reads C as en_US; the last duplicate wins.
        let text = "[Desktop Entry]\nType=Application\nExec=x\nName=A\nName[C]=Classic\nName=B\n";
        assert_eq!(parse(text.as_bytes(), b"a.desktop", &locale("en_US")).unwrap().name, "Classic");
        assert_eq!(parse(text.as_bytes(), b"a.desktop", &locale("en_GB")).unwrap().name, "B");
        // No name: KService's, the file name up to its last dot.
        let nameless = parse(b"[Desktop Entry]\nType=Application\nExec=x\n", b"org.kde.kate.desktop", &locale("C"));
        assert_eq!(nameless.unwrap().name, "org.kde.kate");
    }

    #[test]
    fn values_unescaped_and_keys_with_options() {
        let text =
            "[Desktop Entry]\n  Type = Application \nExec=x\nName=\\sTab\\there\\x41;\\;\\q\nIcon[$e]=/opt/x.png\n";
        let app = entry(text).unwrap();
        assert_eq!((app.name.as_str(), app.icon.as_str()), (" Tab\thereA;\\;\\q", "/opt/x.png"));
        assert_eq!(entry("[Desktop Entry]\nType=Application\nExec[$d]=\n").map(|e| e.kind), None);
    }

    #[test]
    fn locale_from_the_environment_like_qt() {
        let from = |vars: &[(&str, &str)]| {
            let locale = Locale::from_env(|name| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string()));
            (locale.name, locale.language)
        };
        let pair = |name: &str, language: &str| (name.to_string(), language.to_string());
        assert_eq!(from(&[("LANG", "en_US.UTF-8")]), pair("en_US", "en"));
        assert_eq!(from(&[("LANG", "en_US.UTF-8"), ("LC_MESSAGES", "de_AT.UTF-8")]), pair("de_AT", "de"));
        assert_eq!(from(&[("LC_ALL", "sr_RS@latin"), ("LANG", "en_US")]), pair("sr_RS", "sr"));
        assert_eq!(from(&[]), pair("C", "C"));
        assert_eq!(from(&[("LANG", "POSIX"), ("LANGUAGE", "de")]), pair("C", "C"));
        // LANGUAGE only when it contradicts the locale.
        assert_eq!(from(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "de:en")]), pair("de", "de"));
        assert_eq!(from(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "en_GB:en")]), pair("en_GB", "en"));
        assert_eq!(from(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "en")]), pair("en_US", "en"));
    }

    #[test]
    fn programs_found_as_qstandardpaths_finds_them() {
        let root = std::env::temp_dir().join(format!("surfboard-programs-{}", std::process::id()));
        let (bin, other) = (root.join("bin"), root.join("other"));
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(other.join("tool")).unwrap();
        let write = |path: &Path, mode: u32| {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(path, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        write(&bin.join("tool"), 0o755);
        write(&bin.join("text"), 0o644);
        let path = format!("{}::{}", other.display(), bin.display());
        let programs = Programs::with_path(path.as_bytes());
        // A PATH name, past a directory of that name earlier on PATH.
        assert!(programs.found("tool"));
        assert!(!programs.found("text") && !programs.found("missing"));
        assert!(programs.found(bin.join("tool").to_str().unwrap()));
        assert!(!programs.found(bin.join("text").to_str().unwrap()));
        assert!(!programs.found(other.join("tool").to_str().unwrap()));
        // Answers are kept: a program removed meanwhile still reads found.
        std::fs::remove_file(bin.join("tool")).unwrap();
        assert!(programs.found("tool"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn try_exec_is_read_for_applications_only() {
        let app = entry("[Desktop Entry]\nType=Application\nName=A\nExec=a\nTryExec=/opt/a/bin/a\n").unwrap();
        assert_eq!((app.kind, app.try_exec.as_str()), (Kind::Application, "/opt/a/bin/a"));
        let link = entry("[Desktop Entry]\nType=Link\nURL=https://example.org\nTryExec=x\n").unwrap();
        assert_eq!(link.try_exec, "");
        assert_eq!((Kind::NotInstalled.id(), Kind::NotInstalled.label()), ("not-installed", "Not installed"));
    }

    #[test]
    fn desktop_file_names() {
        for name in ["a.desktop", "A.DESKTOP", "old.kdelnk", ".desktop"] {
            assert!(named(name.as_bytes()), "{name}");
        }
        for name in ["a.desktop.txt", "desktop", "a.desktopx", "a-desktop"] {
            assert!(!named(name.as_bytes()), "{name}");
        }
    }
}
