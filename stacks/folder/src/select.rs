//! One bounded selection: scan the folder's metadata, keep the first `limit`
//! matches in the pin's sort order and total every match for the Grid's
//! header. No preview work here.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, PathBuf};
use std::rc::Rc;

use crate::collate;
use crate::compat::{self, Json};
use crate::desktop::{self, Entry};
use crate::kinds::{Kinds, Type};
use crate::mime::{self, Types};

/// Sort by, per folder pin (the folder menu, as macOS's Dock offers it):
/// dates newest first, Name and Kind A to Z, ties by name; `--reverse` turns
/// the whole order round (oldest first, Z to A).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    Name,
    Added,
    #[default]
    Modified,
    Created,
    Kind,
}

impl Sort {
    pub fn parse(text: &str) -> Option<Sort> {
        Some(match text {
            "name" => Sort::Name,
            "added" => Sort::Added,
            "modified" => Sort::Modified,
            "created" => Sort::Created,
            "kind" => Sort::Kind,
            _ => return None,
        })
    }
}

#[derive(Clone)]
pub struct Item {
    pub name: Vec<u8>,
    pub path: PathBuf,
    pub uri: String,
    pub directory: bool,
    pub mime: String,
    pub size: u64,
    pub mtime_ns: i128,
    /// What a desktop entry file launches; None for every other entry.
    pub app: Option<Entry>,
}

impl Item {
    pub fn json(&self) -> Json {
        // A launcher shows its app's name; every row has the app fields, so
        // the UI's model roles keep one type.
        let app = self.app.as_ref();
        Json::Obj(vec![
            ("id", Json::str(&self.uri)),
            ("uri", Json::str(&self.uri)),
            ("path", Json::str(self.path.as_os_str().as_bytes())),
            ("name", app.map_or_else(|| Json::str(&self.name), |app| Json::str(&app.name))),
            ("directory", Json::Bool(self.directory)),
            ("mime", Json::str(&self.mime)),
            ("icon", Json::str(mime::icon(self.directory, &self.mime))),
            ("preview", Json::str("")),
            ("size", Json::Int(self.size as i128)),
            ("mtime_ns", Json::str(self.mtime_ns.to_string())),
            ("app", Json::str(app.map_or("", |app| app.kind.id()))),
            ("app_kind", Json::str(app.map_or("", |app| app.kind.label()))),
            ("app_icon", Json::str(app.map_or("", |app| app.icon.as_str()))),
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

fn ctime_ns(meta: &std::fs::Metadata) -> i128 {
    meta.ctime() as i128 * 1_000_000_000 + meta.ctime_nsec() as i128
}

/// The birth time, from the same statx as the rest (no extra syscall); None
/// on filesystems that keep none.
fn btime_ns(meta: &std::fs::Metadata) -> Option<i128> {
    let born = meta.created().ok()?;
    Some(match born.duration_since(std::time::UNIX_EPOCH) {
        Ok(after) => after.as_nanos() as i128,
        Err(before) => -(before.duration().as_nanos() as i128),
    })
}

/// Date Created: the birth time, else the modification time.
pub fn created_ns(meta: &std::fs::Metadata) -> i128 {
    btime_ns(meta).unwrap_or_else(|| mtime_ns(meta))
}

/// Date Added, which Linux does not record: the birth time, unless the
/// entry's status changed after its last write (a move or rename into the
/// folder, an extraction that kept an old modification time), then that
/// change. An edit moves both times together and keeps the birth time.
pub fn added_ns(meta: &std::fs::Metadata) -> i128 {
    let changed = ctime_ns(meta);
    let modified = mtime_ns(meta);
    if changed > modified {
        changed
    } else {
        btime_ns(meta).unwrap_or(modified)
    }
}

/// What a selected entry sorts by: a date (newest first), or its title's
/// collation key, after its kind label's for Kind (shared by every entry of
/// that type).
enum Key {
    Date(i128),
    Name(collate::Key),
    Kind(Rc<collate::Key>, collate::Key),
}

/// The name an entry shows, filters and sorts by: a launcher's app name, else
/// the file name.
fn title<'a>(name: &'a [u8], app: &'a Option<Entry>) -> &'a [u8] {
    app.as_ref().map_or(name, |app| app.name.as_bytes())
}

struct Ranked {
    name: Vec<u8>,
    meta: std::fs::Metadata,
    app: Option<Entry>,
    key: Key,
    reverse: bool,
}

impl Ord for Ranked {
    fn cmp(&self, other: &Self) -> Ordering {
        let (a, b) = (title(&self.name, &self.app), title(&other.name, &other.app));
        let names = |x: &collate::Key, y: &collate::Key| x.cmp(y).then_with(|| collate::tiebreak(a, b));
        let order = match (&self.key, &other.key) {
            (Key::Date(x), Key::Date(y)) => y.cmp(x).then_with(|| collate::cmp(a, b)),
            (Key::Name(x), Key::Name(y)) => names(x, y),
            (Key::Kind(i, x), Key::Kind(j, y)) => i.cmp(j).then_with(|| names(x, y)),
            _ => unreachable!("one sort per selection"),
        }
        // Titles can repeat (two launchers of one app); file names cannot.
        .then_with(|| self.name.cmp(&other.name));
        if self.reverse { order.reverse() } else { order }
    }
}

impl PartialOrd for Ranked {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Ranked {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Ranked {}

/// A candidate's key before it is built: the name's goes unbuilt unless
/// the candidate makes the selection.
enum Pending {
    Date(i128),
    Name,
    Kind(Rc<collate::Key>),
}

/// The first `limit` candidates so far, the last of them on top: each new
/// one is compared with that last one only, mostly without building its key.
struct Best {
    limit: usize,
    heap: BinaryHeap<Ranked>,
    reverse: bool,
}

impl Best {
    fn offer(&mut self, pending: Pending, name: Vec<u8>, meta: std::fs::Metadata, app: Option<Entry>) {
        let new = title(&name, &app);
        if self.heap.len() == self.limit {
            let last = self.heap.peek().expect("limit is at least 1");
            let old = title(&last.name, &last.app);
            let order = match (&pending, &last.key) {
                (Pending::Date(x), Key::Date(y)) => y.cmp(x).then_with(|| collate::cmp(new, old)),
                (Pending::Name, Key::Name(key)) => {
                    collate::cmp_with(new, key).then_with(|| collate::tiebreak(new, old))
                }
                (Pending::Kind(label), Key::Kind(last_label, key)) => label
                    .cmp(last_label)
                    .then_with(|| collate::cmp_with(new, key))
                    .then_with(|| collate::tiebreak(new, old)),
                _ => unreachable!("one sort per selection"),
            }
            .then_with(|| name.cmp(&last.name));
            let order = if self.reverse { order.reverse() } else { order };
            if order != Ordering::Less {
                return;
            }
            self.heap.pop();
        }
        let key = match pending {
            Pending::Date(date) => Key::Date(date),
            Pending::Name => Key::Name(collate::key(title(&name, &app))),
            Pending::Kind(label) => Key::Kind(label, collate::key(title(&name, &app))),
        };
        self.heap.push(Ranked { name, meta, app, key, reverse: self.reverse });
    }
}

/// The selection in each sort's natural order, as most tests ask for it.
#[cfg(test)]
pub fn select(
    folder: &OsStr,
    limit: usize,
    query: &str,
    hidden: bool,
    sort: Sort,
    types: &Types,
    kinds: &Kinds,
) -> Result<Selection, Error> {
    select_with(folder, limit, query, hidden, sort, false, types, kinds)
}

/// The first `limit` entries in the sort's order, or with `reverse` its
/// reverse: the last ones, reversed.
#[allow(clippy::too_many_arguments)]
pub fn select_with(
    folder: &OsStr,
    limit: usize,
    query: &str,
    hidden: bool,
    sort: Sort,
    reverse: bool,
    types: &Types,
    kinds: &Kinds,
) -> Result<Selection, Error> {
    if !(1..=50).contains(&limit) {
        return Err(Error::Limit);
    }
    let folder = compat::absolute(folder);
    let query = compat::casefold(query);
    let mut totals = Totals::default();
    let mut best = Best { limit, heap: BinaryHeap::with_capacity(limit + 1), reverse };
    // Each kind label's collation key, by MIME type, built on first sight.
    let mut labels: Vec<Option<Rc<collate::Key>>> = Vec::new();
    let mut label = |mime: Type| {
        if labels.len() <= mime {
            labels.resize(mime + 1, None);
        }
        labels[mime].get_or_insert_with(|| Rc::new(collate::key(kinds.label(mime).as_bytes()))).clone()
    };
    let mut app_labels: Vec<(desktop::Kind, Rc<collate::Key>)> = Vec::new();
    let mut app_label = |kind: desktop::Kind| match app_labels.iter().find(|(k, _)| *k == kind) {
        Some((_, key)) => key.clone(),
        None => {
            let key = Rc::new(collate::key(kind.label().as_bytes()));
            app_labels.push((kind, key.clone()));
            key
        }
    };
    // A launcher filters and sorts by its app's name, so with a query or a
    // Name or Kind sort every one is read during the scan; otherwise only the
    // selected ones are.
    let read_all = !query.is_empty() || matches!(sort, Sort::Name | Sort::Kind);
    let locale = desktop::Locale::system();
    let programs = desktop::Programs::system();
    // Launchers open relative to the folder, opened once the first needs it.
    let opened = std::cell::OnceCell::new();
    let launcher = |name: &[u8], size: u64| {
        let folder = opened.get_or_init(|| std::fs::File::open(&folder).ok()).as_ref()?;
        desktop::read(folder, name, size, &locale, &programs)
    };
    let matches = |title: &[u8]| query.is_empty() || compat::casefold(&String::from_utf8_lossy(title)).contains(&query);
    for entry in std::fs::read_dir(&folder).map_err(Error::Io)? {
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name().into_vec();
        if !hidden && name.starts_with(b".") {
            continue;
        }
        totals.entries += 1;
        let named = desktop::named(&name);
        if !named && !matches(&name) {
            continue;
        }
        // Follows symlinks, as os.DirEntry.stat() does. The entry's own
        // metadata is a statx relative to the open folder (no walk of the
        // whole path per entry); only a symlink needs its target's.
        let meta = match entry.metadata() {
            Ok(meta) if meta.file_type().is_symlink() => std::fs::metadata(compat::join(&folder, &name)),
            other => other,
        };
        let Ok(meta) = meta else {
            if !named || matches(&name) {
                totals.skipped += 1;
            }
            continue;
        };
        if !(meta.is_dir() || meta.is_file()) {
            continue;
        }
        let app = if named && read_all && meta.is_file() { launcher(&name, meta.len()) } else { None };
        if named && !matches(title(&name, &app)) {
            continue;
        }
        totals.matches += 1;
        if meta.is_dir() {
            totals.directories += 1;
        } else {
            totals.bytes += meta.len();
        }
        let pending = match sort {
            Sort::Modified => Pending::Date(mtime_ns(&meta)),
            Sort::Added => Pending::Date(added_ns(&meta)),
            Sort::Created => Pending::Date(created_ns(&meta)),
            Sort::Name => Pending::Name,
            Sort::Kind => Pending::Kind(match &app {
                Some(app) => app_label(app.kind),
                None => label(kinds.of(&name, meta.is_dir())),
            }),
        };
        best.offer(pending, name, meta, app);
    }
    let items = best
        .heap
        .into_sorted_vec()
        .into_iter()
        .map(|Ranked { name, meta, app, .. }| {
            let path = compat::join(&folder, &name);
            let directory = meta.is_dir();
            let app = match app {
                None if !read_all && desktop::named(&name) && meta.is_file() => launcher(&name, meta.len()),
                app => app,
            };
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
                app,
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
        let kinds = Kinds::system();
        let result = select(root.as_os_str(), 50, "", false, Sort::Modified, &types, &kinds).unwrap();
        assert_eq!(result.totals.entries, 8600);
        assert_eq!(result.items.len(), 50);
        assert_eq!(names(&result)[0], "entry-08599.txt");
        let filtered = select(root.as_os_str(), 8, "00001", false, Sort::Modified, &types, &kinds).unwrap();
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
        let kinds = Kinds::system();
        let result = select(link.as_os_str(), 50, "", false, Sort::Modified, &types, &kinds).unwrap();
        expected.sort();
        assert_eq!(names(&result), expected);
        assert!(result.items.iter().any(|i| i.name.contains(&b'\n') && i.uri.contains("%0A")));
        assert_eq!(result.items[0].path, link.join(" leading space "));
        assert_eq!(select(link.as_os_str(), 50, "", true, Sort::Modified, &types, &kinds).unwrap().items.len(), 5);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn symlinked_entries_take_their_targets_metadata() {
        let root = temp();
        let folder = root.join("folder");
        fs::create_dir(&folder).unwrap();
        let target = root.join("target.bin");
        fs::write(&target, b"twelve bytes").unwrap();
        fs::create_dir(root.join("target dir")).unwrap();
        std::os::unix::fs::symlink(&target, folder.join("file link")).unwrap();
        std::os::unix::fs::symlink(root.join("target dir"), folder.join("folder link")).unwrap();
        std::os::unix::fs::symlink(root.join("gone"), folder.join("dangling")).unwrap();
        let (types, kinds) = (Types::builtin(), Kinds::system());
        let result = select(folder.as_os_str(), 50, "", false, Sort::Name, &types, &kinds).unwrap();
        assert_eq!(names(&result), ["file link", "folder link"]);
        assert_eq!((result.items[0].size, result.items[1].directory), (12, true));
        assert_eq!((result.totals.matches, result.totals.skipped, result.totals.directories), (2, 1, 1));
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
        let kinds = Kinds::system();
        let result = select(root.as_os_str(), 5, "", false, Sort::Modified, &types, &kinds).unwrap();
        assert_eq!(result.items.len(), 5);
        assert_eq!((result.totals.matches, result.totals.directories), (63, 3));
        assert_eq!(result.totals.bytes, (0..60).sum::<u64>());
        let filtered = select(root.as_os_str(), 5, "DIR", false, Sort::Modified, &types, &kinds).unwrap();
        assert_eq!((filtered.totals.matches, filtered.totals.directories, filtered.totals.bytes), (3, 3, 0));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_limit_and_missing_folder() {
        let types = Types::builtin();
        let kinds = Kinds::system();
        assert!(matches!(select(OsStr::new("/tmp"), 51, "", false, Sort::Modified, &types, &kinds), Err(Error::Limit)));
        assert!(matches!(select(OsStr::new("/tmp"), 0, "", false, Sort::Modified, &types, &kinds), Err(Error::Limit)));
        match select(OsStr::new("/nonexistent-surfboard-test-folder"), 50, "", false, Sort::Modified, &types, &kinds) {
            Err(Error::Io(error)) => assert_eq!(error.kind(), io::ErrorKind::NotFound),
            _ => panic!("expected a missing folder"),
        }
    }

    #[test]
    fn unavailable_reasons() {
        let types = Types::builtin();
        let kinds = Kinds::system();
        let reason = |path: &Path| match select(path.as_os_str(), 50, "", false, Sort::Modified, &types, &kinds) {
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

    /// Folder (inode/directory), JPEG, PNG and plain text, as
    /// shared-mime-info names them.
    fn kinds_fixture(root: &Path) -> Kinds {
        let mime = root.join("mime");
        for (file, comment) in [
            ("inode/directory.xml", "folder"),
            ("image/jpeg.xml", "JPEG image"),
            ("image/png.xml", "PNG image"),
            ("text/plain.xml", "plain text document"),
        ] {
            let path = mime.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("<mime-type><comment>{comment}</comment></mime-type>")).unwrap();
        }
        fs::write(mime.join("globs2"), "50:image/jpeg:*.jpg\n50:image/png:*.png\n50:text/plain:*.txt\n").unwrap();
        Kinds::new(vec![mime], vec![String::new()])
    }

    fn sorted(folder: &Path, sort: Sort, limit: usize, kinds: &Kinds) -> Vec<String> {
        names(&select(folder.as_os_str(), limit, "", false, sort, &Types::builtin(), kinds).unwrap())
    }

    #[test]
    fn name_and_kind_sort_like_the_file_manager() {
        let root = temp();
        let kinds = kinds_fixture(&root);
        let folder = root.join("folder");
        fs::create_dir(&folder).unwrap();
        for name in ["file10.txt", "File2.txt", "file1.txt", "b.png", "a.jpg", "Z.jpg", "_notes.txt"] {
            File::create(folder.join(name)).unwrap();
        }
        fs::create_dir(folder.join("Sub")).unwrap();
        assert_eq!(
            sorted(&folder, Sort::Name, 50, &kinds),
            ["_notes.txt", "a.jpg", "b.png", "file1.txt", "File2.txt", "file10.txt", "Sub", "Z.jpg"]
        );
        // Folder, JPEG image, Plain text document, PNG image; by name within.
        assert_eq!(
            sorted(&folder, Sort::Kind, 50, &kinds),
            ["Sub", "a.jpg", "Z.jpg", "_notes.txt", "file1.txt", "File2.txt", "file10.txt", "b.png"]
        );
        assert_eq!(sorted(&folder, Sort::Kind, 3, &kinds), ["Sub", "a.jpg", "Z.jpg"]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn dates_added_created_and_modified() {
        let root = temp();
        let kinds = kinds_fixture(&root);
        let (folder, elsewhere) = (root.join("folder"), root.join("elsewhere"));
        fs::create_dir(&folder).unwrap();
        fs::create_dir(&elsewhere).unwrap();
        let pause = || std::thread::sleep(Duration::from_millis(20));
        fs::write(folder.join("edited"), b"first").unwrap();
        pause();
        fs::write(elsewhere.join("moved"), b"made elsewhere").unwrap();
        pause();
        fs::write(folder.join("new"), b"made here").unwrap();
        pause();
        fs::rename(elsewhere.join("moved"), folder.join("moved")).unwrap();
        pause();
        fs::write(folder.join("edited"), b"edited later").unwrap();
        if fs::metadata(folder.join("new")).unwrap().created().is_err() {
            eprintln!("no birth times here: Date Added and Created checks skipped");
            return fs::remove_dir_all(root).unwrap();
        }
        // The move counts as arrival, the edit does not.
        assert_eq!(sorted(&folder, Sort::Added, 50, &kinds), ["moved", "new", "edited"]);
        assert_eq!(sorted(&folder, Sort::Created, 50, &kinds), ["new", "moved", "edited"]);
        assert_eq!(sorted(&folder, Sort::Modified, 50, &kinds), ["edited", "new", "moved"]);
        // An extraction keeps an old modification time; it arrived now.
        let extracted = folder.join("extracted");
        fs::write(&extracted, b"x").unwrap();
        stamp(&extracted, 1_000_000_000);
        assert_eq!(sorted(&folder, Sort::Added, 1, &kinds), ["extracted"]);
        assert_eq!(sorted(&folder, Sort::Modified, 50, &kinds).last().unwrap(), "extracted");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bounded_selection_equals_a_full_sort() {
        let root = temp();
        let kinds = kinds_fixture(&root);
        let folder = root.join("folder");
        fs::create_dir(&folder).unwrap();
        // Repeating dates, names that differ only in case or zeros, digits,
        // punctuation, non-ASCII and folders.
        let stems = ["img", "IMG", "Img 2", "img 10", "img 02", "_a", "é", "e", "Zz", "notes", "日本"];
        let extensions = [".jpg", ".png", ".txt", ".JPG", ""];
        let mut i = 0u64;
        for stem in stems {
            for extension in extensions {
                let path = folder.join(format!("{stem}{extension}"));
                if extension.is_empty() && i % 2 == 0 {
                    fs::create_dir(&path).unwrap();
                } else {
                    File::create(&path).unwrap();
                }
                stamp(&path, (i * 7919 % 13) * 1_000_000_000);
                i += 1;
            }
        }
        // Launchers whose app names repeat each other's and the files'.
        for (file, entry) in [
            ("zz.desktop", "Type=Application\nExec=x\nName=img"),
            ("app.desktop", "Type=Application\nExec=x\nName=Zz"),
            ("dup.desktop", "Type=Application\nExec=x\nName=Zz"),
            ("link.desktop", "Type=Link\nURL=https://example.org\nName=notes"),
            ("gone.desktop", "Type=Application\nExec=x\nName=img\nTryExec=/nonexistent/surfboard-gone"),
            ("plain.desktop", "Name=Plain"),
        ] {
            let path = folder.join(file);
            fs::write(&path, format!("[Desktop Entry]\n{entry}\n")).unwrap();
            stamp(&path, (i * 7919 % 13) * 1_000_000_000);
            i += 1;
        }
        let (locale, dir) = (desktop::Locale::system(), File::open(&folder).unwrap());
        let programs = desktop::Programs::system();
        let all: Vec<(Vec<u8>, std::fs::Metadata, Option<Entry>)> = fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap())
            .map(|e| {
                let (name, meta) = (e.file_name().into_vec(), e.metadata().unwrap());
                let app = desktop::named(&name).then(|| desktop::read(&dir, &name, meta.len(), &locale, &programs)).flatten();
                (name, meta, app)
            })
            .collect();
        assert_eq!(all.iter().filter(|(.., app)| app.is_some()).count(), 5);
        for sort in [Sort::Name, Sort::Added, Sort::Modified, Sort::Created, Sort::Kind] {
            let mut reference: Vec<Ranked> = all
                .iter()
                .map(|(name, meta, app)| {
                    // Date sorts read launchers only once selected: their ties
                    // go by file name.
                    let app = &app.clone().filter(|_| matches!(sort, Sort::Name | Sort::Kind));
                    let title = title(name, app);
                    let key = match sort {
                        Sort::Modified => Key::Date(mtime_ns(meta)),
                        Sort::Added => Key::Date(added_ns(meta)),
                        Sort::Created => Key::Date(created_ns(meta)),
                        Sort::Name => Key::Name(collate::key(title)),
                        Sort::Kind => {
                            let label = match app {
                                Some(app) => app.kind.label().to_string(),
                                None => kinds.label(kinds.of(name, meta.is_dir())),
                            };
                            Key::Kind(Rc::new(collate::key(label.as_bytes())), collate::key(title))
                        }
                    };
                    Ranked { name: name.clone(), meta: meta.clone(), app: app.clone(), key, reverse: false }
                })
                .collect();
            reference.sort();
            let expected: Vec<String> =
                reference.iter().map(|r| String::from_utf8_lossy(&r.name).into_owned()).collect();
            // Reversed: the same total order turned round, ties included.
            let reversed: Vec<String> = expected.iter().rev().cloned().collect();
            for limit in [1, 2, 7, 50] {
                let got = sorted(&folder, sort, limit, &kinds);
                assert_eq!(got, expected[..limit.min(expected.len())], "{sort:?} limit {limit}");
                let got = names(
                    &select_with(folder.as_os_str(), limit, "", false, sort, true, &Types::builtin(), &kinds)
                        .unwrap(),
                );
                assert_eq!(got, reversed[..limit.min(reversed.len())], "{sort:?} reversed limit {limit}");
            }
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn json_fields_match_the_python_adapter() {
        let root = temp();
        let file = root.join("a b.PNG");
        fs::write(&file, b"xyz").unwrap();
        stamp(&file, 1_500_000_000_123_456_789);
        fs::create_dir(root.join("sub")).unwrap();
        let types = Types::builtin();
        let kinds = Kinds::system();
        let selection = select(root.as_os_str(), 50, "", false, Sort::Modified, &types, &kinds).unwrap();
        let image = selection.items.iter().find(|i| !i.directory).unwrap();
        let uri = compat::file_uri(&file);
        assert_eq!(
            image.json().dump(),
            format!(
                "{{\"id\": \"{uri}\", \"uri\": \"{uri}\", \"path\": \"{}\", \"name\": \"a b.PNG\", \"directory\": false, \
                 \"mime\": \"image/png\", \"icon\": \"image-x-generic\", \"preview\": \"\", \"size\": 3, \
                 \"mtime_ns\": \"1500000000123456789\", \"app\": \"\", \"app_kind\": \"\", \"app_icon\": \"\"}}",
                file.display()
            )
        );
        let dir = selection.items.iter().find(|i| i.directory).unwrap();
        assert_eq!((dir.mime.as_str(), mime::icon(true, &dir.mime)), ("inode/directory", "folder"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn launchers_whose_program_is_missing_read_not_installed() {
        let root = temp();
        let kinds = kinds_fixture(&root);
        let folder = root.join("folder");
        fs::create_dir(&folder).unwrap();
        let app = |name: &str, try_exec: &str| {
            let entry = format!("[Desktop Entry]\nType=Application\nName={name}\nExec=x\n{try_exec}\n");
            fs::write(folder.join(format!("{name}.desktop")), entry).unwrap();
        };
        app("Gone", "TryExec=/nonexistent/surfboard-gone");
        app("Here", "TryExec=sh");
        app("Plain", "");
        File::create(folder.join("notes.txt")).unwrap();
        let selection =
            select(folder.as_os_str(), 50, "", false, Sort::Kind, &Types::builtin(), &kinds).unwrap();
        let names: Vec<String> =
            selection.items.iter().map(|i| String::from_utf8_lossy(&i.name).into_owned()).collect();
        // Application, then Not installed, then the text file's kind.
        assert_eq!(names, ["Here.desktop", "Plain.desktop", "Gone.desktop", "notes.txt"]);
        let json = selection.items[2].json().dump();
        let fields = "\"app\": \"not-installed\", \"app_kind\": \"Not installed\", \"app_icon\": \"\"}";
        assert!(json.ends_with(fields), "{json}");
        assert!(json.contains("\"name\": \"Gone\""), "{json}");
    }

    #[test]
    fn launchers_show_filter_and_sort_by_their_app() {
        let root = temp();
        let kinds = kinds_fixture(&root);
        let folder = root.join("folder");
        fs::create_dir(&folder).unwrap();
        let firefox = "[Desktop Entry]\nType=Application\nName=Firefox\nIcon=firefox\nExec=firefox %u\n";
        fs::write(folder.join("org.mozilla.firefox.desktop"), firefox).unwrap();
        let docs = "[Desktop Entry]\nType=Link\nName=Docs\nURL=https://example.org\n";
        fs::write(folder.join("zz.desktop"), docs).unwrap();
        fs::write(folder.join("broken.desktop"), "[Desktop Entry]\nName=Broken\n").unwrap();
        for name in ["a.txt", "b.txt"] {
            File::create(folder.join(name)).unwrap();
        }
        let order = ["a.txt", "b.txt", "broken.desktop", "zz.desktop", "org.mozilla.firefox.desktop"];
        let files = |selection: &Selection| -> Vec<String> {
            selection.items.iter().map(|i| String::from_utf8_lossy(&i.name).into_owned()).collect()
        };
        let select =
            |sort, limit, query| select(folder.as_os_str(), limit, query, false, sort, &Types::builtin(), &kinds);
        // By the names shown: Docs and Firefox, not zz and org.mozilla.
        assert_eq!(files(&select(Sort::Name, 50, "").unwrap()), order);
        assert_eq!(files(&select(Sort::Name, 4, "").unwrap()), order[..4]);
        // Application, the unknown type's name, Plain text document, Web link.
        assert_eq!(
            files(&select(Sort::Kind, 50, "").unwrap()),
            ["org.mozilla.firefox.desktop", "broken.desktop", "a.txt", "b.txt", "zz.desktop"]
        );
        let found = select(Sort::Modified, 50, "FIRE").unwrap();
        assert_eq!((files(&found), found.totals.matches), (vec!["org.mozilla.firefox.desktop".to_string()], 1));
        assert!(select(Sort::Modified, 50, "mozilla").unwrap().items.is_empty());
        assert_eq!(files(&select(Sort::Modified, 50, "broken").unwrap()), ["broken.desktop"]);
        // Without a query a date sort reads only the selected launchers.
        let dated = select(Sort::Modified, 50, "").unwrap();
        let app = |file: &str| dated.items.iter().find(|i| i.name == file.as_bytes()).unwrap();
        let json = app("org.mozilla.firefox.desktop").json().dump();
        assert!(json.contains("\"name\": \"Firefox\""), "{json}");
        let fields = "\"app\": \"application\", \"app_kind\": \"Application\", \"app_icon\": \"firefox\"}";
        assert!(json.ends_with(fields), "{json}");
        assert_eq!(app("zz.desktop").app.as_ref().map(|a| (a.kind.id(), a.kind.label())), Some(("link", "Web link")));
        assert_eq!(app("broken.desktop").app, None);
        // An unreadable launcher or one that is no regular file stays a plain entry.
        if unsafe { libc::geteuid() } != 0 {
            use std::os::unix::fs::PermissionsExt;
            let locked = folder.join("org.mozilla.firefox.desktop");
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
            // Then the file name filters ("fire" is in it) and shows.
            let selection = select(Sort::Name, 50, "fire").unwrap();
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();
            assert_eq!(selection.items.len(), 1);
            assert!(selection.items[0].app.is_none());
        }
        fs::create_dir(folder.join("folder.desktop")).unwrap();
        assert!(select(Sort::Name, 50, "").unwrap().items.iter().any(|i| i.directory && i.app.is_none()));
        fs::remove_dir_all(root).unwrap();
    }
}
