//! Which preview to make next: photos before videos, and no video started
//! once the opening's video budget is spent or when videos are off or above
//! the size limit. Shared by the workers; the clock is passed in.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::cache::Kind;
use crate::select::Item;
use crate::video;

pub struct Schedule {
    jobs: Vec<(Item, Kind)>,
    next: Mutex<usize>,
    deadline: Instant,
    videos: bool,
    video_limit: Option<u64>,
}

impl Schedule {
    /// The selection's images and videos; other items have no preview.
    pub fn new(items: Vec<Item>, deadline: Instant, videos: bool, video_limit: Option<u64>) -> Self {
        let kind = |item: &Item| match item.mime.split('/').next() {
            _ if item.directory => None,
            Some("image") => Some(Kind::Image),
            Some("video") => Some(Kind::Video),
            _ => None,
        };
        let mut jobs: Vec<(Item, Kind)> = items.into_iter().filter_map(|item| kind(&item).map(|k| (item, k))).collect();
        // Stable: photos keep their order ahead of videos.
        jobs.sort_by_key(|(_, kind)| *kind == Kind::Video);
        Schedule { jobs, next: Mutex::new(0), deadline, videos, video_limit }
    }

    /// The next job and its timeout (the per-video limit or what is left of
    /// the budget, whichever is shorter), or None when nothing is left.
    pub fn take(&self, now: Instant) -> Option<(&Item, Kind, Duration)> {
        let mut next = self.next.lock().unwrap_or_else(|e| e.into_inner());
        while let Some((item, kind)) = self.jobs.get(*next) {
            *next += 1;
            let remaining = self.deadline.saturating_duration_since(now);
            if *kind == Kind::Video
                && (!self.videos || !video::within_limit(item.size, self.video_limit) || remaining.is_zero())
            {
                continue;
            }
            return Some((item, *kind, remaining.min(video::VIDEO_TIMEOUT)));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn item(name: &str, mime: &str, size: u64) -> Item {
        Item {
            name: name.as_bytes().to_vec(),
            path: PathBuf::from(name),
            uri: format!("file:///{name}"),
            directory: false,
            mime: mime.into(),
            size,
            mtime_ns: 0,
        }
    }

    fn names(schedule: &Schedule, times: &[Instant]) -> Vec<String> {
        let mut out = Vec::new();
        for &now in times {
            if let Some((item, _, _)) = schedule.take(now) {
                out.push(String::from_utf8_lossy(&item.name).into_owned());
            }
        }
        out
    }

    #[test]
    fn photos_first_and_no_video_starts_after_the_budget() {
        let items = vec![item("1.mp4", "video/mp4", 1), item("2.mp4", "video/mp4", 1), item("photo.png", "image/png", 1),
                         item("notes.txt", "text/plain", 1)];
        let start = Instant::now();
        let schedule = Schedule::new(items.clone(), start + video::VIDEO_BATCH, true, None);
        // The first video exhausts the budget: the second is never started.
        let taken = names(&schedule, &[start, start, start + Duration::from_secs(21), start]);
        assert_eq!(taken, ["photo.png", "1.mp4"]);
        let (_, _, timeout) = Schedule::new(items, start + Duration::from_secs(1), true, None).take(start).unwrap();
        assert_eq!(timeout, Duration::from_secs(1), "a short budget shortens the timeout");
    }

    #[test]
    fn videos_off_or_over_the_limit_keep_their_icons() {
        let mut items = vec![item("photo.png", "image/png", 1), item("small.mp4", "video/mp4", 10),
                             item("large.mp4", "video/mp4", 2000)];
        items.push(Item { directory: true, ..item("folder.png", "inode/directory", 0) });
        let now = Instant::now();
        let run = |videos, limit| {
            let schedule = Schedule::new(items.clone(), now + video::VIDEO_BATCH, videos, limit);
            let mut out = names(&schedule, &[now; 5]);
            out.sort();
            out
        };
        assert_eq!(run(true, None), ["large.mp4", "photo.png", "small.mp4"]);
        assert_eq!(run(false, None), ["photo.png"]);
        assert_eq!(run(true, Some(1000)), ["photo.png", "small.mp4"]);
    }
}
