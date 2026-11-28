//! GLib's environment lookups, without GLib (docs/gtk-free-host.md): the
//! XDG base and user directories, the user's name, the locale's language
//! list, `PATH` lookups and local time stamps, each as GLib 2.90 computes
//! them (gutils.c, gutilsprivate.c, gfileutils.c).

use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

fn env_nonempty(key: &str) -> Option<OsString> {
    std::env::var_os(key).filter(|value| !value.is_empty())
}

/// `g_get_home_dir`: `$HOME` when set, else the password database.
pub fn home_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home);
    }
    passwd_field(|entry| entry.pw_dir).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

/// `g_get_user_name`: the password database's name for this user.
pub fn user_name() -> String {
    passwd_field(|entry| entry.pw_name)
        .map(|name| String::from_utf8_lossy(&name.into_vec()).into_owned())
        .unwrap_or_else(|| "somebody".to_string())
}

fn passwd_field(field: impl Fn(&libc::passwd) -> *mut libc::c_char) -> Option<OsString> {
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut buffer = vec![0 as libc::c_char; 16 * 1024];
    let mut found: *mut libc::passwd = std::ptr::null_mut();
    // SAFETY: getpwuid_r writes into `entry` and `buffer`, both owned here.
    let status = unsafe {
        libc::getpwuid_r(libc::getuid(), &mut entry, buffer.as_mut_ptr(), buffer.len(), &mut found)
    };
    if status != 0 || found.is_null() {
        return None;
    }
    let value = field(&entry);
    if value.is_null() {
        return None;
    }
    // SAFETY: a NUL-terminated string inside `buffer`.
    let bytes = unsafe { std::ffi::CStr::from_ptr(value) }.to_bytes();
    Some(OsString::from_vec(bytes.to_vec()))
}

/// `g_get_user_cache_dir`: `$XDG_CACHE_HOME`, else `~/.cache`.
pub fn user_cache_dir() -> PathBuf {
    env_nonempty("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home_dir().join(".cache"))
}

/// `g_get_user_data_dir`: `$XDG_DATA_HOME`, else `~/.local/share`.
pub fn user_data_dir() -> PathBuf {
    env_nonempty("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home_dir().join(".local/share"))
}

/// `g_get_user_config_dir`: `$XDG_CONFIG_HOME`, else `~/.config`.
pub fn user_config_dir() -> PathBuf {
    env_nonempty("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home_dir().join(".config"))
}

/// `g_get_system_data_dirs`: `$XDG_DATA_DIRS` split on `:` (empty entries
/// kept, as `g_strsplit` keeps them), else `/usr/local/share/:/usr/share/`.
pub fn system_data_dirs() -> Vec<PathBuf> {
    let dirs = env_nonempty("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share/:/usr/share/".into());
    dirs.as_bytes().split(|&byte| byte == b':').map(|dir| PathBuf::from(std::ffi::OsStr::from_bytes(dir))).collect()
}

/// `g_get_system_config_dirs`: `$XDG_CONFIG_DIRS`, else `/etc/xdg`.
pub fn system_config_dirs() -> Vec<PathBuf> {
    let dirs = env_nonempty("XDG_CONFIG_DIRS").unwrap_or_else(|| "/etc/xdg".into());
    dirs.as_bytes().split(|&byte| byte == b':').map(|dir| PathBuf::from(std::ffi::OsStr::from_bytes(dir))).collect()
}

/// The XDG user directories GLib knows (`GUserDirectory`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UserDirectory {
    Desktop,
    Documents,
    Downloads,
    Music,
    Pictures,
    PublicShare,
    Templates,
    Videos,
}

impl UserDirectory {
    fn key(self) -> &'static str {
        match self {
            Self::Desktop => "XDG_DESKTOP_DIR",
            Self::Documents => "XDG_DOCUMENTS_DIR",
            Self::Downloads => "XDG_DOWNLOAD_DIR",
            Self::Music => "XDG_MUSIC_DIR",
            Self::Pictures => "XDG_PICTURES_DIR",
            Self::PublicShare => "XDG_PUBLICSHARE_DIR",
            Self::Templates => "XDG_TEMPLATES_DIR",
            Self::Videos => "XDG_VIDEOS_DIR",
        }
    }
}

/// `g_get_user_special_dir`: from `user-dirs.dirs`; the desktop falls back
/// to `~/Desktop`, the others to none.
pub fn user_special_dir(directory: UserDirectory) -> Option<PathBuf> {
    let home = home_dir();
    let found = std::fs::read(user_config_dir().join("user-dirs.dirs"))
        .ok()
        .and_then(|text| special_dir_from(&text, &home, directory));
    match found {
        Some(path) => Some(path),
        None if directory == UserDirectory::Desktop => Some(home.join("Desktop")),
        None => None,
    }
}

/// `load_user_special_dirs_from_string` (gutilsprivate.c) for one key: the
/// last valid line wins.
fn special_dir_from(text: &[u8], home: &Path, directory: UserDirectory) -> Option<PathBuf> {
    let mut found = None;
    for line in text.split(|&byte| byte == b'\n') {
        let mut p = trim_blank(line);
        // GLib matches the key by prefix, as strncmp does.
        let Some(rest) = p.strip_prefix(directory.key().as_bytes()) else {
            continue;
        };
        // XDG_DOWNLOAD_DIR is not a prefix of another key, but
        // XDG_DESKTOP_DIR etc. are matched in GLib's order; a longer key
        // that starts with this one does not exist among GLib's names.
        p = trim_blank(rest);
        let Some(rest) = p.strip_prefix(b"=") else { continue };
        p = trim_blank(rest);
        let Some(rest) = p.strip_prefix(b"\"") else { continue };
        p = rest;
        let relative = if let Some(rest) = p.strip_prefix(b"$HOME") {
            if !(rest.starts_with(b"/") || rest.starts_with(b"\"")) {
                continue;
            }
            p = rest;
            true
        } else if p.starts_with(b"/") {
            false
        } else {
            continue;
        };
        let Some(end) = p.iter().rposition(|&byte| byte == b'"') else { continue };
        let mut value = &p[..end];
        let min_len = if relative { 0 } else { 1 };
        while value.len() > min_len && value.ends_with(b"/") {
            value = &value[..value.len() - 1];
        }
        let value = std::ffi::OsStr::from_bytes(value);
        found = Some(if relative { build_filename(home, Path::new(value)) } else { PathBuf::from(value) });
    }
    found
}

fn trim_blank(mut bytes: &[u8]) -> &[u8] {
    while let [b' ' | b'\t', rest @ ..] = bytes {
        bytes = rest;
    }
    bytes
}

/// `g_build_filename(a, b)`: one separator between the parts.
fn build_filename(a: &Path, b: &Path) -> PathBuf {
    let b = b.as_os_str().as_bytes();
    let b = b.strip_prefix(b"/").unwrap_or(b);
    if b.is_empty() {
        a.to_path_buf()
    } else {
        a.join(std::ffi::OsStr::from_bytes(b))
    }
}

/// `g_get_language_names`: the locale's languages for messages, most
/// preferred first, each with its less specific variants, then `C`.
pub fn language_names() -> Vec<String> {
    let value = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|key| std::env::var(key).ok().filter(|value| !value.is_empty()))
        .unwrap_or_else(|| "C".to_string());
    let mut names = Vec::new();
    for locale in value.split(':').filter(|locale| !locale.is_empty()) {
        for variant in locale_variants(locale) {
            if !names.contains(&variant) {
                names.push(variant);
            }
        }
    }
    if !names.iter().any(|name| name == "C") {
        names.push("C".to_string());
    }
    names
}

/// `_g_compute_locale_variants`: `lang_TERRITORY.CODESET@MODIFIER` with
/// each optional part dropped in turn, most specific first.
pub fn locale_variants(locale: &str) -> Vec<String> {
    let (rest, modifier) = match locale.find('@') {
        Some(at) => (&locale[..at], &locale[at..]),
        None => (locale, ""),
    };
    let (rest, codeset) = match rest.find('.') {
        Some(dot) => (&rest[..dot], &rest[dot..]),
        None => (rest, ""),
    };
    let (language, territory) = match rest.find('_') {
        Some(underscore) => (&rest[..underscore], &rest[underscore..]),
        None => (rest, ""),
    };
    const CODESET: u32 = 1;
    const TERRITORY: u32 = 2;
    const MODIFIER: u32 = 4;
    let mask = (if codeset.is_empty() { 0 } else { CODESET })
        | (if territory.is_empty() { 0 } else { TERRITORY })
        | (if modifier.is_empty() { 0 } else { MODIFIER });
    (0..=mask)
        .rev()
        .filter(|i| i & !mask == 0)
        .map(|i| {
            format!(
                "{language}{}{}{}",
                if i & TERRITORY != 0 { territory } else { "" },
                if i & CODESET != 0 { codeset } else { "" },
                if i & MODIFIER != 0 { modifier } else { "" },
            )
        })
        .collect()
}

/// `g_find_program_for_path(program, NULL, working_dir)`: a program with a
/// slash as given (relative ones against `working_dir`), else the first
/// executable, non-directory match on `$PATH` (`/bin:/usr/bin:.` unset).
pub fn find_program(program: &str, working_dir: Option<&Path>) -> Option<PathBuf> {
    if program.is_empty() {
        return None;
    }
    let executable = |path: &Path| {
        let Ok(c_path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return false };
        // SAFETY: a NUL-terminated path.
        let runnable = unsafe { libc::access(c_path.as_ptr(), libc::X_OK) == 0 };
        runnable && !path.is_dir()
    };
    if program.contains('/') {
        let path = match working_dir {
            Some(dir) if !program.starts_with('/') => dir.join(program),
            _ => PathBuf::from(program),
        };
        return executable(&path).then_some(path);
    }
    let search = std::env::var_os("PATH").unwrap_or_else(|| "/bin:/usr/bin:.".into());
    search.as_bytes().split(|&byte| byte == b':').find_map(|dir| {
        let dir = if dir.is_empty() { Path::new(".") } else { Path::new(std::ffi::OsStr::from_bytes(dir)) };
        let dir = match working_dir {
            Some(base) if !dir.is_absolute() => base.join(dir),
            _ => dir.to_path_buf(),
        };
        let candidate = dir.join(program);
        executable(&candidate).then_some(candidate)
    })
}

/// The local time now (or at `unix` seconds) in a `strftime` format, as
/// `GDateTime::format` writes its numeric fields.
pub fn local_time(format: &str, unix: Option<i64>) -> Option<String> {
    let seconds: libc::time_t = match unix {
        Some(seconds) => seconds as libc::time_t,
        // SAFETY: time(NULL) only reads the clock.
        None => unsafe { libc::time(std::ptr::null_mut()) },
    };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: localtime_r fills `tm`; tzset reads the TZ rules first.
    extern "C" {
        fn tzset();
    }
    unsafe {
        tzset();
        if libc::localtime_r(&seconds, &mut tm).is_null() {
            return None;
        }
    }
    let format = std::ffi::CString::new(format).ok()?;
    let mut buffer = [0u8; 256];
    // SAFETY: strftime writes at most buffer.len() bytes.
    let written = unsafe { libc::strftime(buffer.as_mut_ptr().cast(), buffer.len(), format.as_ptr(), &tm) };
    (written > 0).then(|| String::from_utf8_lossy(&buffer[..written]).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_dirs_parse_as_glib_does() {
        let text = b"# comment\nXDG_DESKTOP_DIR=\"$HOME/Desk top/\"\n  XDG_MUSIC_DIR = \"/srv/music//\"\nXDG_VIDEOS_DIR=\"relative\"\nXDG_PICTURES_DIR=\"$HOME\"\nXDG_PICTURES_DIR=\"$HOMEx\"\n";
        let home = Path::new("/home/u");
        assert_eq!(special_dir_from(text, home, UserDirectory::Desktop), Some(PathBuf::from("/home/u/Desk top")));
        assert_eq!(special_dir_from(text, home, UserDirectory::Music), Some(PathBuf::from("/srv/music")));
        assert_eq!(special_dir_from(text, home, UserDirectory::Videos), None);
        assert_eq!(special_dir_from(text, home, UserDirectory::Pictures), Some(PathBuf::from("/home/u")));
        assert_eq!(special_dir_from(text, home, UserDirectory::Downloads), None);
    }

    #[test]
    fn locale_variants_run_most_specific_first() {
        assert_eq!(locale_variants("en_US.UTF-8"), ["en_US.UTF-8", "en_US", "en.UTF-8", "en"]);
        assert_eq!(
            locale_variants("sr_RS@latin"),
            ["sr_RS@latin", "sr@latin", "sr_RS", "sr"]
        );
        assert_eq!(locale_variants("C"), ["C"]);
    }

    #[test]
    fn programs_are_found_on_the_path() {
        assert!(find_program("sh", None).is_some());
        assert!(find_program("surely-not-a-program-here", None).is_none());
        assert_eq!(find_program("/bin/sh", None), Some(PathBuf::from("/bin/sh")));
        assert!(find_program("/", None).is_none(), "directories are not programs");
    }

    #[test]
    fn local_time_formats_numeric_fields() {
        let stamp = local_time("%Y%m%d-%H%M%S", Some(0)).unwrap();
        assert_eq!(stamp.len(), 15);
        assert!(stamp.starts_with("19700101") || stamp.starts_with("19691231"));
    }
}
