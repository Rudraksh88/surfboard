//! One decoder for all Settings windows: one active catalogue and at most
//! one queued replacement. Request guards cancel work on supersession, close
//! or drop. Finished icons stay cached even when their catalogue is cancelled.
//! A catalogue whose decoding panics is dropped; the decoder carries on.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex};

use async_channel::{Receiver, Sender};

static WORKER: LazyLock<Worker> = LazyLock::new(|| Worker::new(super::slim));

/// Keep this guard while a window needs its catalogue. Dropping it cancels
/// the remaining icons; a decoder already inside an icon finishes that one.
pub(crate) struct Request(Arc<AtomicBool>);

impl Drop for Request {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

pub(crate) fn request(json: String) -> (Request, Receiver<String>) {
    WORKER.request(json)
}

struct Job {
    json: String,
    cancelled: Arc<AtomicBool>,
    result: Sender<String>,
}

#[derive(Default)]
struct Queue {
    pending: Option<Job>,
    active: Option<Arc<AtomicBool>>,
    stopped: bool,
}

struct Worker {
    queue: Arc<(Mutex<Queue>, Condvar)>,
}

impl Worker {
    fn new(process: impl Fn(&str, &AtomicBool) -> Option<String> + Send + 'static) -> Self {
        let queue = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let work = queue.clone();
        std::thread::Builder::new()
            .name("settings-icons".into())
            .spawn(move || loop {
                let job = {
                    let (lock, wake) = &*work;
                    let mut state = lock.lock().unwrap();
                    while state.pending.is_none() && !state.stopped {
                        state = wake.wait(state).unwrap();
                    }
                    if state.stopped {
                        return;
                    }
                    let job = state.pending.take().unwrap();
                    state.active = Some(job.cancelled.clone());
                    job
                };
                // Never hold the queue lock while decoding. Cancelling or
                // replacing a request on the GTK thread must stay immediate.
                // This is the host's only decoder: a panic in one catalogue
                // drops that catalogue (its window keeps the one it had) and
                // the worker serves the next request.
                if !job.cancelled.load(Ordering::Relaxed) {
                    match catch_unwind(AssertUnwindSafe(|| process(&job.json, &job.cancelled))) {
                        Ok(Some(output)) if !job.cancelled.load(Ordering::Relaxed) => {
                            let _ = job.result.try_send(output);
                        }
                        Ok(_) => {}
                        Err(_) => {
                            eprintln!("[settings-icons] a catalogue's icons panicked; it was dropped")
                        }
                    }
                }
                work.0.lock().unwrap().active = None;
            })
            .expect("start Settings icon worker");
        Self { queue }
    }

    fn request(&self, json: String) -> (Request, Receiver<String>) {
        let cancelled = Arc::new(AtomicBool::new(false));
        let (result, receiver) = async_channel::bounded(1);
        let job = Job {
            json,
            cancelled: cancelled.clone(),
            result,
        };
        let (lock, wake) = &*self.queue;
        let mut state = lock.lock().unwrap();
        if let Some(active) = &state.active {
            active.store(true, Ordering::Relaxed);
        }
        if let Some(previous) = state.pending.replace(job) {
            previous.cancelled.store(true, Ordering::Relaxed);
        }
        wake.notify_one();
        (Request(cancelled), receiver)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let (lock, wake) = &*self.queue;
        let mut state = lock.lock().unwrap();
        state.stopped = true;
        if let Some(active) = &state.active {
            active.store(true, Ordering::Relaxed);
        }
        if let Some(pending) = state.pending.take() {
            pending.cancelled.store(true, Ordering::Relaxed);
        }
        wake.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    const DEADLINE: Duration = Duration::from_secs(5);

    #[test]
    fn newest_catalogue_replaces_queued_work_without_overlapping_decoders() {
        let (decoded, icons) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        let worker = Worker::new(move |json, cancelled| {
            super::super::slim_with(json, cancelled, |source| {
                decoded.send(source.to_string()).unwrap();
                if source.ends_with("first") {
                    blocked.recv_timeout(DEADLINE).unwrap();
                }
                Some("small".to_string())
            })
        });
        let (_first, first) = worker.request(
            r#"[{"icon":"data:image/png,first"},{"icon":"data:image/png,discarded"}]"#.into(),
        );
        assert_eq!(
            icons.recv_timeout(DEADLINE).unwrap(),
            "data:image/png,first"
        );
        let (middle_guard, middle) = worker.request(r#"[{"icon":"data:image/png,middle"}]"#.into());
        let (_latest, latest) = worker.request(r#"[{"icon":"data:image/png,latest"}]"#.into());
        assert!(middle_guard.0.load(Ordering::Relaxed));
        assert!(
            middle.is_closed(),
            "replaced pending payload is released immediately"
        );
        // A second decoder would have processed another icon while the first
        // was blocked. Neither that nor the replaced catalogue may run.
        assert!(icons.try_recv().is_err());
        release.send(()).unwrap();
        assert_eq!(
            icons.recv_timeout(DEADLINE).unwrap(),
            "data:image/png,latest"
        );
        assert_eq!(latest.recv_blocking().unwrap(), r#"[{"icon":"small"}]"#);
        assert!(
            first.recv_blocking().is_err(),
            "cancelled catalogue sends no result"
        );
        assert!(middle.recv_blocking().is_err());
        assert!(icons.try_recv().is_err());
    }

    #[test]
    fn dropping_the_window_guard_discards_an_in_flight_result() {
        let (started, entered) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        let worker = Worker::new(move |json, _| {
            started.send(()).unwrap();
            blocked.recv_timeout(DEADLINE).unwrap();
            // Even if cancellation happens during the last decode, its
            // result must not be delivered to the closed window.
            Some(json.to_string())
        });
        let (guard, result) = worker.request("catalogue".into());
        entered.recv_timeout(DEADLINE).unwrap();
        drop(guard);
        release.send(()).unwrap();
        assert!(result.recv_blocking().is_err());
    }

    #[test]
    fn a_panicking_catalogue_is_dropped_and_the_worker_keeps_serving() {
        let worker = Worker::new(|json, _| {
            if json == "bad" {
                panic!("decoder failure");
            }
            Some(json.to_string())
        });
        let (_bad_guard, bad) = worker.request("bad".into());
        assert!(bad.recv_blocking().is_err(), "the panicking catalogue sends no result");
        let (_guard, good) = worker.request("good".into());
        assert_eq!(good.recv_blocking().unwrap(), "good");
    }

    #[test]
    fn dropping_a_queued_window_guard_skips_its_decoder() {
        let (started, entered) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        let worker = Worker::new(move |json, _| {
            started.send(json.to_string()).unwrap();
            blocked.recv_timeout(DEADLINE).unwrap();
            Some(json.to_string())
        });
        let (_first, first) = worker.request("first".into());
        assert_eq!(entered.recv_timeout(DEADLINE).unwrap(), "first");
        let (guard, queued) = worker.request("closed".into());
        drop(guard);
        release.send(()).unwrap();
        assert!(first.recv_blocking().is_err());
        assert!(queued.recv_blocking().is_err());
        assert!(
            entered.try_recv().is_err(),
            "closed request must not start decoding"
        );
    }
}
