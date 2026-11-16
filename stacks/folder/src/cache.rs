//! Previews across folders, bounded by count and bytes, in the same files the
//! Python adapter wrote: `<sha256>.png` keyed by the source's path and
//! identity, `<sha256>.skip` for sources that failed recently (a video FFmpeg
//! could not read, an image whose decoder never finished). Private to the
//! user, as the freedesktop standard asks of thumbnails: the folder is 700,
//! its files 600. Callers prune once per run: pruning stats every cached file.

use std::collections::HashMap;
use std::fs::{self, File, FileTimes};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use image::RgbaImage;
use sha2::{Digest, Sha256};

use crate::compat::Json;
use crate::{shared, thumbnail, video};

/// Inspect the header before enforcing the *decoded* working-set limit; JPEGs
/// decode at reduced size, so large photos pass without a full raster.
pub const MAX_DECODE_PIXELS: u64 = 40_000_000;
pub const VIDEO_FAILURE_TTL: Duration = Duration::from_secs(24 * 60 * 60);
/// A cached preview averages about 63 KB, so a MiB holds about 16.
pub const PREVIEWS_PER_MIB: u64 = 16;
/// How long one image may decode before the run gives up on it (on top of a
/// video's extraction timeout). The slowest real decode measured is well under
/// a second; this only catches a decoder that never returns.
pub const DECODE_LIMIT: Duration = Duration::from_secs(10);
/// A temporary this old belongs to no live run (runs end within the stack's
/// 30 s timeout): one killed or crashed left it.
const STALE_TEMPORARY: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Decoded here; another program's thumbnail if that fails.
    Image,
    /// A frame from FFmpeg; never another program's thumbnail (the stack
    /// frames video previews itself, and they follow the video settings).
    Video,
    /// Anything else (PDF, fonts...): only another program's thumbnail.
    Other,
}

/// Extract one video frame to a PNG: source, destination, edge, timeout, byte limit.
pub type Extractor = fn(&Path, &Path, u32, Duration, Option<u64>) -> bool;
/// Decode one image into its preview: source, edge, pixel limit.
pub type Maker = fn(&Path, u32, u64) -> Result<RgbaImage, String>;

/// A preview being made: when the run may give up on it, and the marker that
/// then keeps its source from being tried again for a while.
struct InFlight {
    deadline: Instant,
    failure: PathBuf,
}

type Temporaries = HashMap<PathBuf, InFlight>;

/// The cache's temporaries, locked: while held, no preview can be started.
pub struct Held<'a>(#[allow(dead_code)] MutexGuard<'a, Temporaries>);

pub struct Cache {
    pub root: PathBuf,
    pub entries: u64,
    pub byte_limit: u64,
    pub edge: u32,
    pub markers: usize,
    pub max_video_bytes: Option<u64>,
    pub max_decode_pixels: u64,
    pub decode_limit: Duration,
    pub extract: Extractor,
    pub make: Maker,
    pub tools: fn() -> bool,
    /// The freedesktop thumbnail cache to borrow from (`shared`); None for
    /// none.
    pub shared: Option<PathBuf>,
    tools_available: OnceLock<bool>,
    private: OnceLock<()>,
    temporaries: Mutex<Temporaries>,
}

/// The source's identity: device, inode, modification time (ns) and size.
type Signature = (u64, u64, i128, u64);

fn signature(path: &Path) -> std::io::Result<Signature> {
    let meta = fs::metadata(path)?;
    Ok((meta.dev(), meta.ino(), crate::select::mtime_ns(&meta), meta.size()))
}

/// A `.preview-*.tmp` in the cache while its preview is made. Dropping it
/// removes the file and forgets it, also when a decoder panics.
struct Temporary<'a> {
    cache: &'a Cache,
    path: PathBuf,
}

impl Drop for Temporary<'_> {
    fn drop(&mut self) {
        let mut temporaries = self.cache.temporaries();
        let _ = fs::remove_file(&self.path);
        temporaries.remove(&self.path);
    }
}

impl Cache {
    pub fn new(root: PathBuf) -> Self {
        Cache {
            root,
            entries: 64,
            byte_limit: 32 * 1024 * 1024,
            edge: 256,
            markers: 256,
            max_video_bytes: Some(video::MAX_VIDEO_BYTES),
            max_decode_pixels: MAX_DECODE_PIXELS,
            decode_limit: DECODE_LIMIT,
            extract: video::extract_frame,
            make: thumbnail::make,
            tools: video::tools_available,
            shared: None,
            tools_available: OnceLock::new(),
            private: OnceLock::new(),
            temporaries: Mutex::new(HashMap::new()),
        }
    }

    /// Settings → Stacks → Preview cache: `mib` MiB and 16 previews per MiB.
    pub fn with_budget(root: PathBuf, mib: u64) -> Self {
        let mib = mib.max(1);
        Cache { entries: mib * PREVIEWS_PER_MIB, byte_limit: mib * 1024 * 1024, ..Cache::new(root) }
    }

    /// The same name the Python adapter used, so its cache stays valid:
    /// sha256 of `json.dumps([str(source), signature, edge, version])`.
    pub fn key(&self, source: &Path, signature: Signature, kind: Kind) -> String {
        let (dev, ino, mtime, size) = signature;
        let version = match kind {
            Kind::Image | Kind::Other => Json::Int(1),
            Kind::Video => Json::str("video-1"),
        };
        let text = Json::Arr(vec![
            Json::str(source.as_os_str().as_bytes()),
            Json::Arr(vec![Json::Int(dev as i128), Json::Int(ino as i128), Json::Int(mtime), Json::Int(size as i128)]),
            Json::Int(self.edge as i128),
            version,
        ])
        .dump();
        Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// The preview for `source` and whether it was cached. None when the file
    /// changed since the selection (`expected` mtime and size), cannot be
    /// previewed, failed recently or the preview failed; errors mean the same.
    pub fn preview(
        &self,
        source: &Path,
        expected: Option<(&str, u64)>,
        kind: Kind,
        timeout: Duration,
    ) -> std::io::Result<Option<(PathBuf, bool)>> {
        let before = signature(source)?;
        if let Some((mtime, size)) = expected {
            if before.2.to_string() != mtime || before.3 != size {
                return Ok(None);
            }
        }
        // Refused before even looking for an old cached video preview.
        if kind == Kind::Video && !video::within_limit(before.3, self.max_video_bytes) {
            return Ok(None);
        }
        let key = self.key(source, before, kind);
        self.make_private_root()?;
        let destination = self.root.join(format!("{key}.png"));
        if destination.is_file() {
            if intact_png(&destination) {
                if signature(source)? != before {
                    return Ok(None);
                }
                touch(&destination);
                return Ok(Some((destination, true)));
            }
            let _ = fs::remove_file(&destination);
        }
        let failure = self.root.join(format!("{key}.skip"));
        if let Ok(meta) = fs::metadata(&failure) {
            let age = meta.modified().ok().and_then(|m| SystemTime::now().duration_since(m).ok());
            if age.is_some_and(|age| age < VIDEO_FAILURE_TTL) {
                return Ok(None);
            }
            let _ = fs::remove_file(&failure);
        }
        // Resolved once per run, not per video. Missing tools are not a
        // media failure: installing them must work on the next opening.
        if kind == Kind::Video && (!*self.tools_available.get_or_init(self.tools) || timeout.is_zero()) {
            return Ok(None);
        }
        // Looked up before any temporary: most such files have none.
        let borrowed = match kind {
            Kind::Other => match self.shared_thumbnail(source, before) {
                None => return Ok(None),
                found => found,
            },
            _ => None,
        };
        let extraction = if kind == Kind::Video { timeout } else { Duration::ZERO };
        let temporary = self.temporary(&failure, Instant::now() + extraction + self.decode_limit)?;
        let published = match self.generate(source, &temporary.path, kind, timeout, before, &failure, borrowed) {
            Some(()) if signature(source).ok() == Some(before) => {
                fs::rename(&temporary.path, &destination).ok().map(|_| (destination, false))
            }
            _ => None,
        };
        Ok(published)
    }

    /// The preview in `temporary`: decoded from the source (an image), a video
    /// frame, or another program's thumbnail (`borrowed`, or for an image this
    /// adapter cannot decode). All of them go through `make`: the same size,
    /// filters and PNG as any preview.
    #[allow(clippy::too_many_arguments)]
    fn generate(
        &self,
        source: &Path,
        temporary: &Path,
        kind: Kind,
        timeout: Duration,
        before: Signature,
        failure: &Path,
        borrowed: Option<PathBuf>,
    ) -> Option<()> {
        let make = |path: &Path| (self.make)(path, self.edge, self.max_decode_pixels);
        let preview = match (kind, borrowed) {
            (_, Some(thumbnail)) => make(&thumbnail),
            (Kind::Video, None) => {
                if !(self.extract)(source, temporary, self.edge, timeout, self.max_video_bytes) {
                    // A shortened end-of-batch attempt is retried next opening.
                    // Full-budget failures expire too, so transient problems
                    // cannot suppress an unchanged file for good.
                    if timeout >= video::VIDEO_TIMEOUT && signature(source).ok() == Some(before) {
                        mark(failure);
                    }
                    return None;
                }
                make(temporary)
            }
            (_, None) => make(source).or_else(|error| match self.shared_thumbnail(source, before) {
                Some(thumbnail) => make(&thumbnail),
                None => Err(error),
            }),
        };
        thumbnail::save_png(&preview.ok()?, temporary).ok()
    }

    /// Another program's valid thumbnail of `source`, if borrowing is on.
    fn shared_thumbnail(&self, source: &Path, before: Signature) -> Option<PathBuf> {
        let seconds = i64::try_from(before.2.div_euclid(1_000_000_000)).ok()?;
        shared::find(self.shared.as_ref()?, source, seconds, before.3)
    }

    /// The cache folder, created 700 and narrowed to it if it was wider: its
    /// previews are small copies of what the files show.
    fn make_private_root(&self) -> std::io::Result<()> {
        if self.private.get().is_some() {
            return Ok(());
        }
        if let Some(parent) = self.root.parent() {
            fs::create_dir_all(parent)?;
        }
        match fs::DirBuilder::new().mode(0o700).create(&self.root) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let mode = fs::metadata(&self.root)?.permissions().mode();
                if mode & 0o077 != 0 {
                    let _ = fs::set_permissions(&self.root, fs::Permissions::from_mode(mode & 0o7700));
                }
            }
            other => other?,
        }
        let _ = self.private.set(());
        Ok(())
    }

    fn temporaries(&self) -> MutexGuard<'_, Temporaries> {
        self.temporaries.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A fresh `.preview-*.tmp` in the cache, tracked until dropped so a
    /// cancelled or abandoned run can remove it.
    fn temporary(&self, failure: &Path, deadline: Instant) -> std::io::Result<Temporary<'_>> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        loop {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = self.root.join(format!(".preview-{}-{n}.tmp", std::process::id()));
            let mut temporaries = self.temporaries();
            // 600, and the published preview with it (it is renamed).
            match File::options().write(true).create_new(true).mode(0o600).open(&path) {
                Ok(_) => {
                    temporaries.insert(path.clone(), InFlight { deadline, failure: failure.to_path_buf() });
                    return Ok(Temporary { cache: self, path });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
    }

    /// How many previews in the making are past their deadline.
    pub fn overdue(&self, now: Instant) -> usize {
        self.temporaries().values().filter(|job| job.deadline <= now).count()
    }

    /// Remove every temporary still in flight and keep new ones from being
    /// made: the run is ending on a cancel. Returns the guard to hold until exit.
    pub fn abandon(&self) -> Held<'_> {
        let temporaries = self.temporaries();
        for path in temporaries.keys() {
            let _ = fs::remove_file(path);
        }
        Held(temporaries)
    }

    /// End a run whose remaining previews never finish: their sources are
    /// marked failed (not tried again until the marker expires), and every
    /// temporary goes as in `abandon`.
    pub fn give_up(&self, now: Instant) -> Held<'_> {
        let temporaries = self.temporaries();
        for (path, job) in temporaries.iter() {
            if job.deadline <= now {
                mark(&job.failure);
            }
            let _ = fs::remove_file(path);
        }
        Held(temporaries)
    }

    /// Keep the newest `entries` previews within `byte_limit`, and the newest
    /// `markers` failure markers apart from them: failed media must never
    /// displace usable previews. Only our own files are touched: hashed
    /// previews and markers, and temporaries a killed run left behind.
    pub fn prune(&self) -> std::io::Result<()> {
        let mut files = Vec::new();
        let mut markers = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let Ok(entry) = entry else { continue };
            let path = entry.path();
            let name = entry.file_name();
            if name.as_bytes().starts_with(b".preview-") && name.as_bytes().ends_with(b".tmp") {
                let modified = fs::symlink_metadata(&path).and_then(|m| m.modified());
                if modified.is_ok_and(|m| m.elapsed().is_ok_and(|age| age > STALE_TEMPORARY)) {
                    let _ = fs::remove_file(&path);
                }
                continue;
            }
            let (Some(stem), Some(ext)) = (path.file_stem(), path.extension()) else { continue };
            let stem = stem.as_bytes();
            if stem.len() != 64 || !stem.iter().all(|b| b"0123456789abcdef".contains(b)) {
                continue;
            }
            let Ok(meta) = fs::metadata(&path) else { continue };
            let mtime = crate::select::mtime_ns(&meta);
            match ext.as_bytes() {
                b"png" => files.push((mtime, path, meta.len())),
                b"skip" => markers.push((mtime, path)),
                _ => {}
            }
        }
        files.sort_by(|a, b| b.cmp(a));
        let mut used = 0;
        for (index, (_, path, size)) in files.iter().enumerate() {
            used += size;
            if index as u64 >= self.entries || used > self.byte_limit {
                let _ = fs::remove_file(path);
            }
        }
        markers.sort_by(|a, b| b.cmp(a));
        for (_, path) in markers.iter().skip(self.markers) {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

/// A whole, undamaged PNG: its signature, then chunks whose checksums hold,
/// up to IEND. Previews are published by rename, so anything else is damage
/// from outside, and Qt would show it as nothing (as Pillow's `verify()`).
fn intact_png(path: &Path) -> bool {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    let Ok(bytes) = fs::read(path) else { return false };
    let Some(mut rest) = bytes.strip_prefix(SIGNATURE) else { return false };
    while rest.len() >= 12 {
        let length = u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
        let (Some(chunk), Some(crc)) = (rest.get(4..8 + length), rest.get(8 + length..12 + length)) else {
            return false;
        };
        if crc32fast::hash(chunk) != u32::from_be_bytes([crc[0], crc[1], crc[2], crc[3]]) {
            return false;
        }
        if chunk.starts_with(b"IEND") {
            return true;
        }
        rest = &rest[12 + length..];
    }
    false
}

/// A failure marker: an empty file (600) whose age is what counts.
fn mark(path: &Path) {
    let _ = File::options().write(true).create(true).truncate(true).mode(0o600).open(path);
}

/// Most recently used first when pruning.
fn touch(path: &Path) {
    let now = SystemTime::now();
    if let Ok(file) = File::options().write(true).open(path) {
        let _ = file.set_times(FileTimes::new().set_accessed(now).set_modified(now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba};
    use std::collections::HashSet;
    use std::ffi::OsStr;
    use std::sync::atomic::AtomicUsize;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("surfboard-cache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn png(path: &Path, width: u32, height: u32, colour: [u8; 4]) {
        RgbaImage::from_pixel(width, height, Rgba(colour)).save(path).unwrap();
    }

    fn pngs(cache: &Cache) -> HashSet<PathBuf> {
        glob(&cache.root, "png")
    }

    fn glob(dir: &Path, ext: &str) -> HashSet<PathBuf> {
        fs::read_dir(dir)
            .map(|entries| {
                entries.flatten().map(|e| e.path()).filter(|p| p.extension() == Some(OsStr::new(ext))).collect()
            })
            .unwrap_or_default()
    }

    fn stamp(path: &Path, seconds: u64) {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
        File::options().write(true).open(path).unwrap().set_times(FileTimes::new().set_modified(time)).unwrap();
    }

    fn fake_frame(_: &Path, destination: &Path, edge: u32, _: Duration, _: Option<u64>) -> bool {
        RgbImage::from_pixel(edge, edge / 2, Rgb([0, 0, 255])).save_with_format(destination, image::ImageFormat::Png).is_ok()
    }

    fn preview(cache: &Cache, source: &Path) -> Option<(PathBuf, bool)> {
        cache.preview(source, None, Kind::Image, video::VIDEO_TIMEOUT).unwrap()
    }

    fn video(cache: &Cache, source: &Path) -> Option<(PathBuf, bool)> {
        cache.preview(source, None, Kind::Video, video::VIDEO_TIMEOUT).unwrap()
    }

    fn with_tools(mut cache: Cache, extract: Extractor) -> Cache {
        cache.tools = || true;
        cache.extract = extract;
        cache
    }

    #[test]
    fn keys_match_the_python_cache() {
        // Expected values from Python: sha256(json.dumps([...]).encode()).
        let cache = Cache::new(PathBuf::from("/x"));
        let source = PathBuf::from(OsStr::from_bytes(b"/tmp/f/caf\xe9.jpg"));
        assert_eq!(cache.key(&source, (1, 2, 3, 4), Kind::Image), "af33cf890e6cfb6af964207757bc46b0bd62e88a455a1645c4f4347e15239e9c");
        assert_eq!(
            cache.key(Path::new("/home/user/Downloads/a b.png"), (2049, 1234567, 1790000000123456789, 4242), Kind::Video),
            "9c19a5e5ac5679fe696760ee45ee7ae50f771cf2555d77e7a1b1d423f6bed49d"
        );
    }

    #[test]
    fn jpeg_downsamples_before_the_working_set_limit() {
        let root = temp("jpeg");
        let image = RgbImage::from_pixel(2048, 1024, Rgb([0, 128, 0]));
        image.save(root.join("photo.jpg")).unwrap();
        image.save(root.join("photo.png")).unwrap();
        let mut cache = Cache::new(root.join("cache"));
        cache.max_decode_pixels = 1_000_000;
        assert!(preview(&cache, &root.join("photo.jpg")).is_some());
        assert_eq!(preview(&cache, &root.join("photo.png")), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hit_replacement_and_corrupt_cache() {
        let root = temp("hit");
        let source = root.join("image.png");
        png(&source, 900, 450, [255, 0, 0, 128]);
        let cache = Cache::new(root.join("cache"));
        let (path, hit) = preview(&cache, &source).unwrap();
        assert!(!hit);
        let made = image::open(&path).unwrap().into_rgba8();
        assert_eq!(made.dimensions(), (256, 128));
        assert_eq!(made.get_pixel(0, 0).0[3], 128);
        assert_eq!(preview(&cache, &source), Some((path.clone(), true)));
        fs::write(&path, b"broken").unwrap();
        assert_eq!(preview(&cache, &source), Some((path.clone(), false)));
        // Damage inside the file, with its signature and IEND intact: Qt
        // would show nothing, so it is made again (Pillow's verify() did).
        let mut bytes = fs::read(&path).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xFF;
        fs::write(&path, &bytes).unwrap();
        assert_eq!(preview(&cache, &source), Some((path.clone(), false)));
        assert_eq!(preview(&cache, &source), Some((path.clone(), true)));
        let old = fs::metadata(&source).unwrap();
        std::thread::sleep(Duration::from_millis(10));
        RgbImage::from_pixel(100, 200, Rgb([0, 0, 255])).save(&source).unwrap();
        let expected = crate::select::mtime_ns(&old).to_string();
        assert_eq!(cache.preview(&source, Some((&expected, old.len())), Kind::Image, video::VIDEO_TIMEOUT).unwrap(), None);
        assert_ne!(preview(&cache, &source).unwrap().0, path);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn eviction_is_bounded_across_files_and_bad_images_fall_back() {
        let root = temp("evict");
        let mut cache = Cache::new(root.join("cache"));
        cache.entries = 2;
        for i in 0..5u8 {
            let source = root.join(format!("{i}.png"));
            png(&source, 50, 50, [i, 0, 0, 255]);
            preview(&cache, &source).unwrap();
        }
        // Generating does not prune; the adapter prunes once per run.
        assert_eq!(pngs(&cache).len(), 5);
        cache.prune().unwrap();
        assert_eq!(pngs(&cache).len(), 2);
        let broken = root.join("broken.png");
        fs::write(&broken, b"not an image").unwrap();
        assert_eq!(preview(&cache, &broken), None);
        cache.byte_limit = 1;
        cache.prune().unwrap();
        assert!(pngs(&cache).is_empty());
        assert!(glob(&cache.root, "tmp").is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn prune_removes_temporaries_only_a_killed_run_left() {
        let root = temp("stale");
        let cache = Cache::new(root.join("cache"));
        fs::create_dir_all(&cache.root).unwrap();
        let (old, fresh) = (cache.root.join(".preview-1-0.tmp"), cache.root.join(".preview-2-0.tmp"));
        let other = cache.root.join(".other.tmp");
        for path in [&old, &fresh, &other] {
            fs::write(path, b"partial").unwrap();
        }
        let hour_ago = SystemTime::now() - Duration::from_secs(3600);
        for path in [&old, &other] {
            File::options().write(true).open(path).unwrap().set_times(FileTimes::new().set_modified(hour_ago)).unwrap();
        }
        cache.prune().unwrap();
        assert!(!old.exists() && fresh.exists() && other.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_cache_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let root = temp("private");
        let source = root.join("photo.png");
        png(&source, 64, 64, [0, 0, 255, 255]);
        let cache = Cache::new(root.join("fresh"));
        let (made, _) = preview(&cache, &source).unwrap();
        assert_eq!((mode(&cache.root), mode(&made)), (0o700, 0o600));
        // A folder an older adapter made (755) is narrowed.
        let old = root.join("old");
        fs::create_dir(&old).unwrap();
        fs::set_permissions(&old, fs::Permissions::from_mode(0o755)).unwrap();
        preview(&Cache::new(old.clone()), &source).unwrap();
        assert_eq!(mode(&old), 0o700);
        // Failure markers too.
        fn failing(_: &Path, _: &Path, _: u32, _: Duration, _: Option<u64>) -> bool {
            false
        }
        let clip = root.join("clip.mp4");
        File::create(&clip).unwrap();
        let cache = with_tools(Cache::new(root.join("fresh")), failing);
        assert_eq!(video(&cache, &clip), None);
        assert_eq!(glob(&cache.root, "skip").iter().map(|m| mode(m)).collect::<Vec<_>>(), [0o600]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn other_programs_thumbnails_fill_in_what_the_adapter_cannot_read() {
        use crate::shared::tests::kio_thumbnail;
        let root = temp("shared");
        let (files, thumbnails) = (root.join("files"), root.join("thumbnails"));
        fs::create_dir_all(&files).unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = files.join(name);
            fs::write(&path, bytes).unwrap();
            path
        };
        let (pdf, bare, heic, clip) = (file("report (1).pdf", b"%PDF"), file("notes.pdf", b"%PDF"),
                                       file("photo.heic", b"\0\0\0\x18ftypheic"), file("clip.mp4", b"video"));
        kio_thumbnail(&thumbnails, "large", &pdf, 181, 256);
        kio_thumbnail(&thumbnails, "x-large", &heic, 512, 340);
        kio_thumbnail(&thumbnails, "large", &clip, 256, 144);
        fn failing(_: &Path, _: &Path, _: u32, _: Duration, _: Option<u64>) -> bool {
            false
        }
        let mut cache = with_tools(Cache::new(root.join("cache")), failing);
        cache.shared = Some(thumbnails.clone());
        let other = |cache: &Cache, source: &Path| cache.preview(source, None, Kind::Other, Duration::ZERO).unwrap();
        // A PDF: the thumbnail, made a preview of our own, then a cache hit.
        let (made, hit) = other(&cache, &pdf).unwrap();
        assert!(!hit);
        assert_eq!(image::image_dimensions(&made).unwrap(), (181, 256));
        assert_eq!(other(&cache, &pdf), Some((made, true)));
        // None to borrow: nothing made, not even a temporary.
        assert_eq!(other(&cache, &bare), None);
        assert!(glob(&cache.root, "tmp").is_empty());
        // An image the adapter cannot decode: scaled down to our edge.
        let (made, _) = preview(&cache, &heic).unwrap();
        assert_eq!(image::image_dimensions(&made).unwrap(), (256, 170));
        // Videos are ours or nothing.
        assert_eq!(video(&cache, &clip), None);
        // A thumbnail older than its file no longer counts.
        std::thread::sleep(Duration::from_millis(1100));
        fs::write(&pdf, b"%PDF changed").unwrap();
        assert_eq!(other(&cache, &pdf), None);
        // Borrowing off: only what the adapter makes itself.
        cache.shared = None;
        assert_eq!(other(&cache, &files.join("report (1).pdf")), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn budget_in_mib_bounds_count_and_bytes() {
        let cache = Cache::with_budget(PathBuf::from("/nonexistent"), 64);
        assert_eq!((cache.entries, cache.byte_limit), (1024, 64 * 1024 * 1024));
        assert_eq!(Cache::with_budget(PathBuf::from("/x"), 4096).entries, 65536);
    }

    #[test]
    fn failed_video_is_remembered_but_change_and_expiry_retry() {
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        fn failing(_: &Path, _: &Path, _: u32, _: Duration, _: Option<u64>) -> bool {
            CALLS.fetch_add(1, Ordering::SeqCst);
            false
        }
        let root = temp("remember");
        let source = root.join("source.ts");
        fs::write(&source, "export const value = 1;").unwrap();
        for _ in 0..2 {
            assert_eq!(video(&with_tools(Cache::new(root.join("cache")), failing), &source), None);
        }
        assert_eq!(CALLS.load(Ordering::SeqCst), 1);
        let marker = glob(&root.join("cache"), "skip").into_iter().next().unwrap();
        let old = SystemTime::now() - VIDEO_FAILURE_TTL - Duration::from_secs(1);
        File::options().write(true).open(&marker).unwrap().set_times(FileTimes::new().set_modified(old)).unwrap();
        video(&with_tools(Cache::new(root.join("cache")), failing), &source);
        assert_eq!(CALLS.load(Ordering::SeqCst), 2);
        std::thread::sleep(Duration::from_millis(10));
        fs::write(&source, "export const value = \"changed\";").unwrap();
        video(&with_tools(Cache::new(root.join("cache")), failing), &source);
        assert_eq!(CALLS.load(Ordering::SeqCst), 3);
        assert!(glob(&root.join("cache"), "tmp").is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn short_budget_failure_does_not_suppress_the_next_full_attempt() {
        fn failing(_: &Path, _: &Path, _: u32, _: Duration, _: Option<u64>) -> bool {
            false
        }
        let root = temp("short");
        let source = root.join("clip.mp4");
        File::create(&source).unwrap();
        let cache = with_tools(Cache::new(root.join("cache")), failing);
        assert_eq!(cache.preview(&source, None, Kind::Video, Duration::from_millis(10)).unwrap(), None);
        assert!(fs::read_dir(&cache.root).unwrap().next().is_none());
        let cache = with_tools(Cache::new(root.join("cache")), fake_frame);
        assert!(video(&cache, &source).is_some());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failure_markers_do_not_evict_image_previews() {
        fn failing(_: &Path, _: &Path, _: u32, _: Duration, _: Option<u64>) -> bool {
            false
        }
        let root = temp("markers");
        let (photos, project) = (root.join("photos"), root.join("project"));
        fs::create_dir_all(&photos).unwrap();
        fs::create_dir_all(&project).unwrap();
        let mut cache = with_tools(Cache::new(root.join("cache")), failing);
        cache.entries = 3;
        let mut made = Vec::new();
        for i in 0..2 {
            let source = photos.join(format!("{i}.png"));
            png(&source, 32, 32, [255, 0, 0, 255]);
            let (path, _) = preview(&cache, &source).unwrap();
            stamp(&path, 100 + i);
            made.push((source, path));
        }
        for i in 0..6 {
            // More failures than the preview entry limit.
            let source = project.join(format!("{i}.ts"));
            File::create(&source).unwrap();
            video(&cache, &source);
        }
        let photo = photos.join("fresh.png");
        png(&photo, 32, 32, [255, 0, 0, 255]);
        let (fresh, _) = preview(&cache, &photo).unwrap();
        made.push((photo, fresh));
        assert_eq!(glob(&cache.root, "skip").len(), 6);
        assert_eq!(pngs(&cache), made.iter().map(|(_, p)| p.clone()).collect());
        for (source, path) in &made {
            assert_eq!(preview(&cache, source), Some((path.clone(), true)));
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn marker_cap_prunes_oldest_without_counting_previews_or_bytes() {
        let root = temp("markercap");
        let mut cache = Cache::new(root.join("cache"));
        (cache.entries, cache.markers) = (2, 2);
        let mut made = Vec::new();
        for i in 0..2 {
            let source = root.join(format!("{i}.png"));
            png(&source, 32, 32, [0, 0, 255, 255]);
            let (path, _) = preview(&cache, &source).unwrap();
            stamp(&path, 10 + i);
            made.push(path);
        }
        let before: Vec<_> = made.iter().map(|p| (fs::read(p).unwrap(), fs::metadata(p).unwrap().modified().unwrap())).collect();
        cache.byte_limit = made.iter().map(|p| fs::metadata(p).unwrap().len()).sum();
        let mut markers = Vec::new();
        for (i, modified) in [300, 100, 400, 200].into_iter().enumerate() {
            let marker = cache.root.join(format!("{i:064x}.skip"));
            // Even a nonempty marker must not consume the preview byte budget.
            fs::write(&marker, b"marker payload").unwrap();
            stamp(&marker, modified);
            markers.push(marker);
        }
        cache.prune().unwrap();
        assert_eq!(glob(&cache.root, "skip"), [markers[0].clone(), markers[2].clone()].into_iter().collect());
        assert_eq!(pngs(&cache), made.iter().cloned().collect());
        let after: Vec<_> = made.iter().map(|p| (fs::read(p).unwrap(), fs::metadata(p).unwrap().modified().unwrap())).collect();
        assert_eq!(before, after);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_tools_are_checked_once_and_never_leave_markers() {
        static CHECKS: AtomicUsize = AtomicUsize::new(0);
        fn missing() -> bool {
            CHECKS.fetch_add(1, Ordering::SeqCst);
            false
        }
        fn never(_: &Path, _: &Path, _: u32, _: Duration, _: Option<u64>) -> bool {
            panic!("missing tools spawned extraction")
        }
        let root = temp("tools");
        let mut cache = Cache::new(root.join("cache"));
        (cache.tools, cache.extract) = (missing, never);
        for name in ["clip.mp4", "other.webm"] {
            File::create(root.join(name)).unwrap();
            assert_eq!(video(&cache, &root.join(name)), None);
        }
        assert_eq!(CHECKS.load(Ordering::SeqCst), 1);
        assert!(glob(&cache.root, "skip").is_empty());
        // Installing the tools works on the next opening.
        assert!(video(&with_tools(Cache::new(root.join("cache")), fake_frame), &root.join("clip.mp4")).is_some());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn size_boundaries_and_the_setting_decide_before_cache_or_extractor() {
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        fn counting(source: &Path, destination: &Path, edge: u32, timeout: Duration, max: Option<u64>) -> bool {
            CALLS.fetch_add(1, Ordering::SeqCst);
            fake_frame(source, destination, edge, timeout, max)
        }
        let root = temp("sizes");
        let max = video::MAX_VIDEO_BYTES;
        for size in [max - 1, max, max + 1] {
            let source = root.join(format!("{size}.mp4"));
            File::create(&source).unwrap().set_len(size).unwrap();
            let cache = with_tools(Cache::new(root.join(format!("cache-{size}"))), counting);
            let before = CALLS.load(Ordering::SeqCst);
            let made = video(&cache, &source);
            assert_eq!(made.is_some(), size <= max);
            assert_eq!(CALLS.load(Ordering::SeqCst) - before, (size <= max) as usize);
            if size > max {
                assert!(!cache.root.exists());
            }
        }
        // The limit follows the setting (None: no limit), and a preview made
        // under a larger limit is not shown under a smaller one.
        let limit = 100_000_000;
        let source = root.join("over.mp4");
        File::create(&source).unwrap().set_len(limit + 1).unwrap();
        let mut unlimited = with_tools(Cache::new(root.join("shared")), counting);
        unlimited.max_video_bytes = None;
        assert!(video(&unlimited, &source).is_some());
        let mut limited = with_tools(Cache::new(root.join("shared")), counting);
        limited.max_video_bytes = Some(limit);
        assert_eq!(video(&limited, &source), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn video_hits_growth_replacement_and_shared_eviction() {
        let root = temp("videohits");
        let (first, second) = (root.join("first"), root.join("second"));
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        let source = first.join("video.mp4");
        fs::write(&source, b"video").unwrap();
        let mut cache = with_tools(Cache::new(root.join("cache")), fake_frame);
        cache.entries = 2;
        let (path, _) = video(&cache, &source).unwrap();
        assert_eq!(video(&cache, &source), Some((path.clone(), true)));
        let before = fs::metadata(&source).unwrap();
        std::thread::sleep(Duration::from_millis(10));
        fs::write(&source, b"replaced video").unwrap();
        let expected = crate::select::mtime_ns(&before).to_string();
        assert_eq!(cache.preview(&source, Some((&expected, before.len())), Kind::Video, video::VIDEO_TIMEOUT).unwrap(), None);
        let (replacement, _) = video(&cache, &source).unwrap();
        assert_ne!(path, replacement);
        File::options().write(true).open(&source).unwrap().set_len(video::MAX_VIDEO_BYTES + 1).unwrap();
        assert_eq!(video(&cache, &source), None);
        // A cache shared across folders keeps its bound once the run prunes.
        let photo = second.join("photo.png");
        png(&photo, 32, 32, [255, 0, 0, 255]);
        preview(&cache, &photo);
        cache.prune().unwrap();
        assert_eq!(pngs(&cache).len(), 2);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn replaced_source_and_failed_extraction_never_publish() {
        fn replacing(source: &Path, destination: &Path, edge: u32, timeout: Duration, max: Option<u64>) -> bool {
            fake_frame(source, destination, edge, timeout, max);
            std::thread::sleep(Duration::from_millis(10));
            fs::write(source, b"replacement").is_ok()
        }
        fn failing(_: &Path, _: &Path, _: u32, _: Duration, _: Option<u64>) -> bool {
            false
        }
        let root = temp("replaced");
        let source = root.join("video.mp4");
        fs::write(&source, b"video").unwrap();
        assert_eq!(video(&with_tools(Cache::new(root.join("cache")), replacing), &source), None);
        assert!(fs::read_dir(root.join("cache")).unwrap().next().is_none());
        assert_eq!(video(&with_tools(Cache::new(root.join("cache")), failing), &source), None);
        assert_eq!(glob(&root.join("cache"), "skip").len(), 1);
        assert!(pngs(&Cache::new(root.join("cache"))).is_empty());
        assert!(glob(&root.join("cache"), "tmp").is_empty());
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod ffmpeg_tests {
    use super::*;
    use std::collections::HashSet;

    fn ffmpeg(args: &[&str]) {
        let status = std::process::Command::new("ffmpeg").args(["-v", "error"]).args(args).status().unwrap();
        assert!(status.success());
    }

    /// Real FFmpeg, when installed: a frame, its cache hit, display rotation,
    /// and a corrupt file falling back to its icon.
    #[test]
    fn real_frames_rotation_cache_and_corrupt_fallback() {
        if !video::tools_available() {
            eprintln!("FFmpeg tools not installed; skipped");
            return;
        }
        let root = std::env::temp_dir().join(format!("surfboard-ffmpeg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let source = root.join("video ' $ spaces.mp4");
        ffmpeg(&["-f", "lavfi", "-i", "testsrc2=size=160x90:rate=10", "-t", "0.3", "-c:v", "mpeg4", "-threads", "1",
                 source.to_str().unwrap()]);
        let cache = Cache::new(root.join("cache"));
        let (path, hit) = cache.preview(&source, None, Kind::Video, video::VIDEO_TIMEOUT).unwrap().unwrap();
        assert!(!hit);
        let frame = image::open(&path).unwrap().into_rgba8();
        assert_eq!(frame.dimensions(), (256, 144));
        let colours: HashSet<_> = frame.pixels().map(|p| p.0).collect();
        assert!(colours.len() > 10);
        assert_eq!(cache.preview(&source, None, Kind::Video, video::VIDEO_TIMEOUT).unwrap(), Some((path, true)));
        let rotated = root.join("portrait.mp4");
        ffmpeg(&["-display_rotation", "90", "-i", source.to_str().unwrap(), "-c", "copy", rotated.to_str().unwrap()]);
        let (portrait, _) = cache.preview(&rotated, None, Kind::Video, video::VIDEO_TIMEOUT).unwrap().unwrap();
        assert_eq!(image::image_dimensions(&portrait).unwrap(), (144, 256));
        let corrupt = root.join("bad.mp4");
        fs::write(&corrupt, b"not a video").unwrap();
        assert_eq!(cache.preview(&corrupt, None, Kind::Video, video::VIDEO_TIMEOUT).unwrap(), None);
        let temporaries = fs::read_dir(&cache.root).unwrap().flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".preview-")).count();
        assert_eq!(temporaries, 0);
        fs::remove_dir_all(root).unwrap();
    }
}
