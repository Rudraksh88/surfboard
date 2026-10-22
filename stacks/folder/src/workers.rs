//! The selection's previews on a few worker threads, photos first, each
//! reported as it is ready. A decoder that never returns (a bug on a malformed
//! file) cannot hold the run: once every live worker is past its preview's
//! deadline, the run ends without them. Workers are detached for that reason;
//! the process exit ends a stuck one. A decoder that panics costs its item.

use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use crate::cache::Cache;
use crate::schedule::Schedule;

/// How often the run looks at its workers between results.
const TICK: Duration = Duration::from_millis(20);

pub struct Preview {
    pub id: String,
    pub path: PathBuf,
    pub hit: bool,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// Every worker finished.
    Finished,
    /// The run was superseded.
    Cancelled,
    /// Every live worker is stuck past its deadline; `Cache::give_up` marks
    /// their sources.
    GaveUp,
}

/// Counts a worker out when its thread ends, also by a panic outside a job.
struct Live(Arc<AtomicUsize>);

impl Drop for Live {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn run(
    cache: Arc<Cache>,
    schedule: Arc<Schedule>,
    workers: usize,
    cancelled: &'static AtomicBool,
    mut report: impl FnMut(Preview),
) -> Outcome {
    let (sender, results) = mpsc::channel();
    let live = Arc::new(AtomicUsize::new(workers));
    for _ in 0..workers {
        let (sender, cache, schedule) = (sender.clone(), cache.clone(), schedule.clone());
        let live = Live(live.clone());
        std::thread::spawn(move || {
            let _live = live;
            while let Some((item, kind, timeout)) = schedule.take(Instant::now()) {
                if cancelled.load(Ordering::SeqCst) {
                    break;
                }
                let expected = item.mtime_ns.to_string();
                let made = panic::catch_unwind(AssertUnwindSafe(|| {
                    cache.preview(&item.path, Some((&expected, item.size)), kind, timeout)
                }));
                if let Ok(Ok(Some((path, hit)))) = made {
                    let _ = sender.send(Preview { id: item.uri.clone(), path, hit });
                }
            }
        });
    }
    drop(sender);
    loop {
        match results.recv_timeout(TICK) {
            Ok(preview) => report(preview),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if cancelled.load(Ordering::SeqCst) {
            return Outcome::Cancelled;
        }
        let working = live.load(Ordering::SeqCst);
        if working > 0 && cache.overdue(Instant::now()) >= working {
            return Outcome::GaveUp;
        }
    }
    if cancelled.load(Ordering::SeqCst) {
        Outcome::Cancelled
    } else {
        Outcome::Finished
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::Kind;
    use crate::select::Item;
    use image::{Rgba, RgbaImage};
    use std::fs;
    use std::path::Path;

    /// Never returns on `stuck*` (the test process ends that thread), panics
    /// on `panic*`.
    fn decoder(path: &Path, edge: u32, _: u64) -> Result<RgbaImage, String> {
        let name = path.file_name().unwrap().to_string_lossy();
        if name.starts_with("stuck") {
            loop {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
        if name.starts_with("panic") {
            panic!("decoder bug on {name}");
        }
        Ok(RgbaImage::from_pixel(edge, edge, Rgba([0, 0, 255, 255])))
    }

    fn items(root: &Path, names: &[&str]) -> Vec<Item> {
        names
            .iter()
            .map(|name| {
                let path = root.join(name);
                fs::write(&path, b"image").unwrap();
                let meta = fs::metadata(&path).unwrap();
                Item {
                    name: name.as_bytes().to_vec(),
                    uri: crate::compat::file_uri(&path),
                    path,
                    directory: false,
                    mime: "image/png".into(),
                    size: meta.len(),
                    mtime_ns: crate::select::mtime_ns(&meta),
                    app: None,
                }
            })
            .collect()
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("surfboard-workers-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn setup(root: &Path, names: &[&str]) -> (Arc<Cache>, Arc<Schedule>) {
        let mut cache = Cache::new(root.join("cache"));
        cache.make = decoder;
        cache.decode_limit = Duration::from_millis(150);
        let schedule = Schedule::new(items(root, names), Instant::now() + Duration::from_secs(20), true, None);
        (Arc::new(cache), Arc::new(schedule))
    }

    fn names(previews: &[Preview]) -> Vec<String> {
        let mut names: Vec<String> =
            previews.iter().map(|p| p.id.rsplit('/').next().unwrap().to_string()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_decode_that_never_returns_ends_the_run_and_is_not_retried() {
        static CANCELLED: AtomicBool = AtomicBool::new(false);
        let root = temp("stuck");
        let (cache, schedule) = setup(&root, &["stuck.png", "a.png", "b.png"]);
        let mut made = Vec::new();
        let started = Instant::now();
        let outcome = run(cache.clone(), schedule, 2, &CANCELLED, |p| made.push(p));
        assert_eq!(outcome, Outcome::GaveUp);
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
        assert_eq!(names(&made), ["a.png", "b.png"]);
        drop(cache.give_up(Instant::now()));
        let temporaries = fs::read_dir(&cache.root).unwrap().flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).count();
        assert_eq!(temporaries, 0);
        // The next opening skips it instead of hanging again.
        let stuck = root.join("stuck.png");
        let started = Instant::now();
        assert_eq!(cache.preview(&stuck, None, Kind::Image, Duration::ZERO).unwrap(), None);
        assert!(started.elapsed() < Duration::from_millis(100));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_decoder_panic_costs_only_its_item() {
        static CANCELLED: AtomicBool = AtomicBool::new(false);
        let root = temp("panic");
        let (cache, schedule) = setup(&root, &["panic.png", "a.png", "b.png"]);
        let mut made = Vec::new();
        assert_eq!(run(cache.clone(), schedule, 2, &CANCELLED, |p| made.push(p)), Outcome::Finished);
        assert_eq!(names(&made), ["a.png", "b.png"]);
        let left: Vec<_> = fs::read_dir(&cache.root).unwrap().flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
        assert!(left.is_empty(), "{left:?}");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_cancel_stops_taking_work() {
        static CANCELLED: AtomicBool = AtomicBool::new(true);
        let root = temp("cancel");
        let (cache, schedule) = setup(&root, &["a.png", "b.png"]);
        let mut made = Vec::new();
        assert_eq!(run(cache, schedule, 2, &CANCELLED, |p| made.push(p)), Outcome::Cancelled);
        assert!(made.is_empty());
        fs::remove_dir_all(root).unwrap();
    }
}
