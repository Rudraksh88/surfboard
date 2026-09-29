//! One bounded selection: scan the folder's metadata, keep the newest `limit`
//! matches and total every match for the Grid's header. No preview work here.

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, PathBuf};

use crate::compat::{self, Json};
use crate::mime::{self, Types};

#[derive(Clone)]
pub struct Item {
    pub name: Vec<u8>,
    pub path: PathBuf,
    pub uri: String,
    pub directory: bool,
    pub mime: String,
    pub size: u64,
    pub mtime_ns: i128,
}

impl Item {
    pub fn json(&self) -> Json {
        Json::Obj(vec![
            ("id", Json::str(&self.uri)),
            ("uri", Json::str(&self.uri)),
            ("path", Json::str(self.path.as_os_str().as_bytes())),
            ("name", Json::str(&self.name)),
            ("directory", Json::Bool(self.directory)),
            ("mime", Json::str(&self.mime)),
            ("icon", Json::str(mime::icon(self.directory, &self.mime))),
            ("preview", Json::str("")),
            ("size", Json::Int(self.size as i128)),
            ("mtime_ns", Json::str(self.mtime_ns.to_string())),
        ])
    }
}

/// Totals over every match of the query (not just the selection): visible
/// entries scanned, matches, stat failures, folders among the matches and
/// bytes of the matching files.
#[derive(Default, Debug, PartialEq)]
pub struct Totals {
    pub entries: u64,
    pub matches: u64,
    pub skipped: u64,
    pub directories: u64,
    pub bytes: u64,
}

pub struct Selection {
    pub folder: PathBuf,
    pub items: Vec<Item>,
    pub totals: Totals,
}

#[derive(Debug)]
pub enum Error {
    Limit,
    Io(io::Error),
}

pub fn mtime_ns(meta: &std::fs::Metadata) -> i128 {
    meta.mtime() as i128 * 1_000_000_000 + meta.mtime_nsec() as i128
}

pub fn select(folder: &OsStr, limit: usize, query: &str, hidden: bool, types: &Types) -> Result<Selection, Error> {
    if !(1..=50).contains(&limit) {
        return Err(Error::Limit);
    }
    let folder = compat::absolute(folder);
    let query = compat::casefold(query);
    let mut totals = Totals::default();
    let mut candidates = Vec::new();
    for entry in std::fs::read_dir(&folder).map_err(Error::Io)? {
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name().into_vec();
        if !hidden && name.starts_with(b".") {
            continue;
        }
        totals.entries += 1;
        if !query.is_empty() && !compat::casefold(&String::from_utf8_lossy(&name)).contains(&query) {
            continue;
        }
        // Follows symlinks, as os.DirEntry.stat() does.
        let path = compat::join(&folder, &name);
        let Ok(meta) = std::fs::metadata(&path) else {
            totals.skipped += 1;
            continue;
        };
        if !(meta.is_dir() || meta.is_file()) {
            continue;
        }
        totals.matches += 1;
        if meta.is_dir() {
            totals.directories += 1;
        } else {
            totals.bytes += meta.len();
        }
        candidates.push((name, path, meta));
    }
    // Newest first, then by name, as heapq.nsmallest on (-mtime_ns, name).
    let order = |a: &(Vec<u8>, PathBuf, std::fs::Metadata), b: &(Vec<u8>, PathBuf, std::fs::Metadata)| {
        mtime_ns(&b.2).cmp(&mtime_ns(&a.2)).then_with(|| compat::py_cmp(&a.0, &b.0))
    };
    if candidates.len() > limit {
        candidates.select_nth_unstable_by(limit - 1, order);
        candidates.truncate(limit);
    }
    candidates.sort_by(order);
    let items = candidates
        .into_iter()
        .map(|(name, path, meta)| {
            let directory = meta.is_dir();
            let mime = if directory {
                "inode/directory".to_string()
            } else {
                types
                    .guess(&String::from_utf8_lossy(&name))
                    .unwrap_or_else(|| "application/octet-stream".into())
            };
            Item {
                uri: compat::file_uri(&path),
                name,
                path,
                directory,
                mime,
                size: meta.len(),
                mtime_ns: mtime_ns(&meta),
            }
        })
        .collect();
    Ok(Selection { folder, items, totals })
}

/// Where drives and network shares come and go: a folder missing under one of
/// these is offline rather than moved or deleted.
const MOUNT_ROOTS: &[&str] = &["/run/media", "/media", "/mnt"];

/// True for a path under a removable or network mount location: the roots
/// above, or a GVFS share in /run/user/<uid>/gvfs. Checks the path as given
/// and with its symlinks resolved as far as they exist.
pub fn on_mount(path: &OsStr) -> bool {
    [normpath(path), realpath(path)].iter().any(|candidate| {
        if MOUNT_ROOTS.iter().any(|root| candidate.starts_with(root)) {
            return true;
        }
        let parts: Vec<Component> = candidate.components().collect();
        parts.len() > 4
            && parts[1] == Component::Normal(OsStr::new("run"))
            && parts[2] == Component::Normal(OsStr::new("user"))
            && parts[4] == Component::Normal(OsStr::new("gvfs"))
    })
}

/// `os.path.abspath`: absolute, with `.` and `..` collapsed lexically.
fn normpath(path: &OsStr) -> PathBuf {
    let absolute = compat::absolute(path);
    let mut out = PathBuf::from("/");
    for component in absolute.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(part) => out.push(part),
            _ => {}
        }
    }
    out
}

/// `os.path.realpath` without `strict`: symlinks resolved while the path
/// exists, the rest appended as written.
fn realpath(path: &OsStr) -> PathBuf {
    let mut pending: Vec<OsString> = compat::absolute(path)
        .components()
        .filter_map(|c| match c {
            Component::Normal(part) => Some(part.to_os_string()),
            Component::ParentDir => Some(OsString::from("..")),
            _ => None,
        })
        .rev()
        .collect();
    let mut resolved = PathBuf::from("/");
    let mut links = 0;
    while let Some(part) = pending.pop() {
        if part == ".." {
            resolved.pop();
            continue;
        }
        let next = resolved.join(&part);
        match std::fs::read_link(&next) {
            Ok(target) if links < 40 => {
                links += 1;
                if target.is_absolute() {
                    resolved = PathBuf::from("/");
                }
                for component in target.components().rev() {
                    match component {
                        Component::Normal(p) => pending.push(p.to_os_string()),
                        Component::ParentDir => pending.push(OsString::from("..")),
                        _ => {}
                    }
                }
            }
            _ => resolved = next,
        }
    }
    resolved
}

/// Why a folder cannot be listed, as a sentence that reads on its own (the
/// Fan's pill) and under the Grid's Unavailable title.
pub fn unavailable_reason(error: &io::Error, folder: &OsStr) -> String {
    match error.kind() {
        io::ErrorKind::NotFound if on_mount(folder) => {
            "This folder's drive or network share isn't connected.".into()
        }
        io::ErrorKind::NotFound => "This folder was moved or deleted.".into(),
        io::ErrorKind::NotADirectory => "This is no longer a folder.".into(),
        io::ErrorKind::PermissionDenied => "You don't have permission to open this folder.".into(),
        _ => {
            let text = match error.raw_os_error() {
                // strerror() alone, as Python's OSError.strerror.
                Some(code) => unsafe { std::ffi::CStr::from_ptr(libc::strerror(code)) }
                    .to_string_lossy()
                    .into_owned(),
                None => error.to_string(),
            };
            format!("{}.", text.trim_end_matches('.'))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File, FileTimes};
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    fn stamp(path: &Path, ns: u64) {
        let time = SystemTime::UNIX_EPOCH + Duration::from_nanos(ns);
        File::options()
            .write(true)
            .open(path)
            .or_else(|_| File::open(path))
            .unwrap()
            .set_times(FileTimes::new().set_modified(time).set_accessed(time))
            .unwrap();
    }

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "surfboard-select-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(selection: &Selection) -> Vec<String> {
        selection.items.iter().map(|i| String::from_utf8_lossy(&i.name).into_owned()).collect()
    }

    #[test]
    fn large_folder_selection_and_filter_before_limit() {
        let root = temp();
        for i in 0..8600u64 {
            let file = root.join(format!("entry-{i:05}.txt"));
            File::create(&file).unwrap();
            stamp(&file, i * 1_000_000);
        }
        let types = Types::builtin();
        let result = select(root.as_os_str(), 50, "", false, &types).unwrap();
        assert_eq!(result.totals.entries, 8600);
        assert_eq!(result.items.len(), 50);
        assert_eq!(names(&result)[0], "entry-08599.txt");
        let filtered = select(root.as_os_str(), 8, "00001", false, &types).unwrap();
        assert_eq!(names(&filtered)[0], "entry-00001.txt");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unusual_names_ties_hidden_and_symlinked_folder() {
        let root = temp();
        let folder = root.join("folder");
        fs::create_dir(&folder).unwrap();
        let mut expected = vec!["a\nline.png", " leading space ", "quote'$.png", "日本語.png"];
        for name in expected.iter().chain([".hidden"].iter()) {
            let path = folder.join(name);
            File::create(&path).unwrap();
            stamp(&path, 100);
        }
        let link = root.join("link");
        std::os::unix::fs::symlink(&folder, &link).unwrap();
        let types = Types::builtin();
        let result = select(link.as_os_str(), 50, "", false, &types).unwrap();
        expected.sort();
        assert_eq!(names(&result), expected);
        assert!(result.items.iter().any(|i| i.name.contains(&b'\n') && i.uri.contains("%0A")));
        assert_eq!(result.items[0].path, link.join(" leading space "));
        assert_eq!(select(link.as_os_str(), 50, "", true, &types).unwrap().items.len(), 5);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn totals_count_every_match_not_just_the_selection() {
        let root = temp();
        for i in 0..60usize {
            fs::write(root.join(format!("file-{i:02}.bin")), vec![b'x'; i]).unwrap();
        }
        for i in 0..3 {
            fs::create_dir(root.join(format!("dir-{i}"))).unwrap();
        }
        fs::write(root.join(".hidden"), vec![b'x'; 1000]).unwrap();
        let types = Types::builtin();
        let result = select(root.as_os_str(), 5, "", false, &types).unwrap();
        assert_eq!(result.items.len(), 5);
        assert_eq!((result.totals.matches, result.totals.directories), (63, 3));
        assert_eq!(result.totals.bytes, (0..60).sum::<u64>());
        let filtered = select(root.as_os_str(), 5, "DIR", false, &types).unwrap();
        assert_eq!((filtered.totals.matches, filtered.totals.directories, filtered.totals.bytes), (3, 3, 0));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_limit_and_missing_folder() {
        let types = Types::builtin();
        assert!(matches!(select(OsStr::new("/tmp"), 51, "", false, &types), Err(Error::Limit)));
        assert!(matches!(select(OsStr::new("/tmp"), 0, "", false, &types), Err(Error::Limit)));
        match select(OsStr::new("/nonexistent-surfboard-test-folder"), 50, "", false, &types) {
            Err(Error::Io(error)) => assert_eq!(error.kind(), io::ErrorKind::NotFound),
            _ => panic!("expected a missing folder"),
        }
    }

    #[test]
    fn unavailable_reasons() {
        let types = Types::builtin();
        let reason = |path: &Path| match select(path.as_os_str(), 50, "", false, &types) {
            Err(Error::Io(error)) => Some(unavailable_reason(&error, path.as_os_str())),
            _ => None,
        };
        let root = temp();
        File::create(root.join("file")).unwrap();
        assert_eq!(reason(&root.join("gone")).unwrap(), "This folder was moved or deleted.");
        assert_eq!(reason(&root.join("file")).unwrap(), "This is no longer a folder.");
        if unsafe { libc::geteuid() } != 0 {
            use std::os::unix::fs::PermissionsExt;
            let locked = root.join("locked");
            fs::create_dir(&locked).unwrap();
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
            let message = reason(&locked);
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
            assert_eq!(message.unwrap(), "You don't have permission to open this folder.");
        }
        // A link into a mount location counts as offline when its target is gone.
        std::os::unix::fs::symlink("/run/media/nobody/USB/Photos", root.join("usb")).unwrap();
        assert_eq!(reason(&root.join("usb")).unwrap(), "This folder's drive or network share isn't connected.");
        assert_eq!(
            reason(Path::new("/run/media/nobody/USB/Photos")).unwrap(),
            "This folder's drive or network share isn't connected."
        );
        let io = io::Error::from_raw_os_error(libc::EIO);
        assert_eq!(unavailable_reason(&io, OsStr::new("/x")), "Input/output error.");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn mount_locations() {
        for path in ["/run/media/me/USB", "/media/disk/a", "/mnt/nas", "/mnt", "/run/user/1000/gvfs/smb-share:server=nas"] {
            assert!(on_mount(OsStr::new(path)), "{path}");
        }
        for path in ["/home/me/mnt", "/run/mediafoo/x", "/mntx", "/run/user/1000/doc/x", "/run/user/1000", "/"] {
            assert!(!on_mount(OsStr::new(path)), "{path}");
        }
    }

    #[test]
    fn json_fields_match_the_python_adapter() {
        let root = temp();
        let file = root.join("a b.PNG");
        fs::write(&file, b"xyz").unwrap();
        stamp(&file, 1_500_000_000_123_456_789);
        fs::create_dir(root.join("sub")).unwrap();
        let types = Types::builtin();
        let selection = select(root.as_os_str(), 50, "", false, &types).unwrap();
        let image = selection.items.iter().find(|i| !i.directory).unwrap();
        let uri = compat::file_uri(&file);
        assert_eq!(
            image.json().dump(),
            format!(
                "{{\"id\": \"{uri}\", \"uri\": \"{uri}\", \"path\": \"{}\", \"name\": \"a b.PNG\", \"directory\": false, \
                 \"mime\": \"image/png\", \"icon\": \"image-x-generic\", \"preview\": \"\", \"size\": 3, \
                 \"mtime_ns\": \"1500000000123456789\"}}",
                file.display()
            )
        );
        let dir = selection.items.iter().find(|i| i.directory).unwrap();
        assert_eq!((dir.mime.as_str(), mime::icon(true, &dir.mime)), ("inode/directory", "folder"));
        fs::remove_dir_all(root).unwrap();
    }
}
