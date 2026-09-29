//! surfboard-stack-folder: one opening, one bounded selection, then its
//! previews; newline-delimited JSON on stdout (`selection`, `preview`...,
//! `done`, or `error`), never shell text. The stack's QML runs one per
//! opening and kills it (SIGTERM) when the opening is superseded.

mod cache;
mod compat;
mod mime;
mod mime_defaults;
mod schedule;
mod select;
mod thumbnail;
mod video;

use std::ffi::OsString;
use std::io::Write;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use cache::Cache;
use compat::Json;
use schedule::Schedule;

/// Parallel preview work; a few cores are plenty for 50 small images.
const MAX_WORKERS: usize = 4;

static TERMINATED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_term(_: libc::c_int) {
    TERMINATED.store(true, Ordering::SeqCst);
}

struct Args {
    folder: OsString,
    limit: usize,
    query: String,
    generation: i64,
    hidden: bool,
    previews: bool,
    video_previews: bool,
    /// Settings → Stacks → Video previews: None has no limit.
    video_limit: Option<u64>,
    cache_mib: u64,
    cache: PathBuf,
}

fn parse(mut raw: impl Iterator<Item = OsString>) -> Result<Args, String> {
    let default_cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache"))
        .join("surfboard/stack-previews");
    let mut args = Args {
        folder: OsString::new(),
        limit: 50,
        query: String::new(),
        generation: 0,
        hidden: false,
        previews: true,
        video_previews: true,
        video_limit: Some(video::MAX_VIDEO_BYTES),
        cache_mib: 64,
        cache: default_cache,
    };
    let mut folder = None;
    while let Some(arg) = raw.next() {
        let text = arg.to_string_lossy().into_owned();
        let (name, inline) = match text.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name.to_string(), Some(OsString::from(value))),
            _ => (text.clone(), None),
        };
        let mut value = || inline.clone().or_else(|| raw.next()).ok_or(format!("{name} expects a value"));
        let number = |v: OsString| v.to_string_lossy().parse::<i64>().map_err(|_| format!("{name}: not a number"));
        match name.as_str() {
            "--limit" => args.limit = number(value()?)?.try_into().unwrap_or(0),
            "--query" => args.query = value()?.to_string_lossy().into_owned(),
            "--generation" => args.generation = number(value()?)?,
            "--hidden" => args.hidden = true,
            "--no-previews" => args.previews = false,
            "--no-video-previews" => args.video_previews = false,
            "--video-limit" => {
                let limit = number(value()?)?;
                if limit < 0 {
                    return Err("--video-limit must be nonnegative (0: no limit)".into());
                }
                args.video_limit = (limit > 0).then_some(limit as u64);
            }
            "--cache-mib" => {
                let mib = number(value()?)?;
                if mib < 1 {
                    return Err("--cache-mib must be at least 1".into());
                }
                args.cache_mib = mib as u64;
            }
            "--cache" => args.cache = PathBuf::from(value()?),
            _ if folder.is_none() && !text.starts_with("--") => folder = Some(arg),
            _ => return Err(format!("unrecognized argument: {text}")),
        }
    }
    args.folder = folder.ok_or("a folder is required")?;
    Ok(args)
}

fn emit(generation: i64, kind: &str, mut fields: Vec<(&'static str, Json)>) {
    let mut message = vec![("type", Json::str(kind)), ("generation", Json::Int(generation as i128))];
    message.append(&mut fields);
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", Json::Obj(message).dump());
    let _ = out.flush();
}

fn elapsed(started: Instant) -> Json {
    Json::Float((started.elapsed().as_secs_f64() * 100_000.0).round() / 100.0)
}

fn main() -> ExitCode {
    // SAFETY: the handler only stores to an atomic.
    unsafe { libc::signal(libc::SIGTERM, on_term as *const () as libc::sighandler_t) };
    let args = match parse(std::env::args_os().skip(1)) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("surfboard-stack-folder: {error}");
            return ExitCode::from(2);
        }
    };
    let started = Instant::now();
    let types = mime::Types::system();
    let selection = match select::select(&args.folder, args.limit, &args.query, args.hidden, &types) {
        Ok(selection) => selection,
        Err(select::Error::Io(error)) => {
            let message = select::unavailable_reason(&error, &args.folder);
            emit(args.generation, "error", vec![("message", Json::str(message))]);
            return ExitCode::from(1);
        }
        Err(select::Error::Limit) => {
            emit(args.generation, "error", vec![("message", Json::str("limit must be between 1 and 50"))]);
            return ExitCode::from(1);
        }
    };
    let totals = &selection.totals;
    emit(args.generation, "selection", vec![
        ("folder", Json::str(selection.folder.clone().into_os_string().into_vec())),
        ("uri", Json::str(compat::file_uri(&selection.folder))),
        ("items", Json::Arr(selection.items.iter().map(|item| item.json()).collect())),
        ("entries", Json::Int(totals.entries as i128)),
        ("matches", Json::Int(totals.matches as i128)),
        ("skipped", Json::Int(totals.skipped as i128)),
        ("directories", Json::Int(totals.directories as i128)),
        ("bytes", Json::Int(totals.bytes as i128)),
        ("elapsed_ms", elapsed(started)),
    ]);
    let (hits, generated) = if args.previews { previews(&args, &selection) } else { (0, 0) };
    emit(args.generation, "done", vec![
        ("hits", Json::Int(hits)),
        ("generated", Json::Int(generated)),
        ("elapsed_ms", elapsed(started)),
    ]);
    ExitCode::SUCCESS
}

/// Previews for the selection, photos first so a slow video never holds them
/// up, on a few worker threads; each one is reported as it is ready.
fn previews(args: &Args, selection: &select::Selection) -> (i128, i128) {
    let mut cache = Cache::with_budget(args.cache.clone(), args.cache_mib);
    cache.max_video_bytes = args.video_limit;
    let schedule = Schedule::new(&selection.items, Instant::now() + video::VIDEO_BATCH, args.video_previews, args.video_limit);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(MAX_WORKERS);
    let (mut hits, mut generated) = (0, 0);
    std::thread::scope(|scope| {
        let (sender, results) = mpsc::channel();
        for _ in 0..workers {
            let (sender, cache, schedule) = (sender.clone(), &cache, &schedule);
            scope.spawn(move || {
                while let Some((item, kind, timeout)) = schedule.take(Instant::now()) {
                    if TERMINATED.load(Ordering::SeqCst) {
                        break;
                    }
                    let expected = item.mtime_ns.to_string();
                    if let Ok(Some((path, hit))) = cache.preview(&item.path, Some((&expected, item.size)), kind, timeout) {
                        let _ = sender.send((item, path, hit));
                    }
                }
            });
        }
        drop(sender);
        loop {
            match results.recv_timeout(Duration::from_millis(20)) {
                Ok((item, path, hit)) => {
                    if hit { hits += 1 } else { generated += 1 }
                    emit(args.generation, "preview", vec![
                        ("id", Json::str(&item.uri)),
                        ("uri", Json::str(compat::file_uri(&path))),
                    ]);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if TERMINATED.load(Ordering::SeqCst) {
                // Superseded: drop half-written previews and go. FFmpeg
                // children die with the process (PR_SET_PDEATHSIG).
                let _held = cache.abandon();
                std::process::exit(0);
            }
        }
    });
    let _ = cache.prune();
    (hits, generated)
}
