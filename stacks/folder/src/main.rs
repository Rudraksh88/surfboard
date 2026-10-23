//! surfboard-stack-folder: one opening, one bounded selection, then its
//! previews; newline-delimited JSON on stdout (`selection`, `preview`...,
//! `done`, or `error`), never shell text. The stack's QML runs one per
//! opening and kills it (SIGTERM) when the opening is superseded.

mod cache;
mod collate;
mod compat;
mod desktop;
mod headers;
mod kinds;
mod mime;
mod mime_defaults;
mod schedule;
mod select;
mod shared;
mod thumbnail;
mod video;
mod workers;

use std::ffi::OsString;
use std::io::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use cache::Cache;
use compat::Json;
use schedule::Schedule;
use workers::Outcome;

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
    sort: select::Sort,
    /// The sort's order turned round (oldest first, Z to A).
    reverse: bool,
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
        sort: select::Sort::default(),
        reverse: false,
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
        // `--name=value` split on bytes: a value need not be UTF-8.
        let bytes = arg.as_bytes();
        let (name, inline) = match bytes.iter().position(|&b| b == b'=') {
            Some(at) if bytes.starts_with(b"--") => (
                String::from_utf8_lossy(&bytes[..at]).into_owned(),
                Some(OsString::from_vec(bytes[at + 1..].to_vec())),
            ),
            _ => (text.clone(), None),
        };
        let mut value = || inline.clone().or_else(|| raw.next()).ok_or(format!("{name} expects a value"));
        let number = |v: OsString| v.to_string_lossy().parse::<i64>().map_err(|_| format!("{name}: not a number"));
        match name.as_str() {
            "--limit" => args.limit = number(value()?)?.try_into().unwrap_or(0),
            "--query" => args.query = value()?.to_string_lossy().into_owned(),
            "--sort" => {
                let sort = value()?.to_string_lossy().into_owned();
                args.sort = select::Sort::parse(&sort)
                    .ok_or(format!("--sort: one of name, added, modified, created, kind, not {sort:?}"))?;
            }
            "--generation" => args.generation = number(value()?)?,
            "--hidden" => args.hidden = true,
            "--no-previews" => args.previews = false,
            "--reverse" => args.reverse = true,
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
    // Preview URIs are absolute, as pathlib's `expanduser().absolute()` made them.
    args.cache = compat::absolute(args.cache.as_os_str());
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
    let args = match parse(std::env::args_os().skip(1)) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("surfboard-stack-folder: {error}");
            return ExitCode::from(2);
        }
    };
    let started = Instant::now();
    let types = mime::Types::system();
    let kinds = kinds::Kinds::system();
    let selection = match select::select_with(
        &args.folder,
        args.limit,
        &args.query,
        args.hidden,
        args.sort,
        args.reverse,
        &types,
        &kinds,
    ) {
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
    let (hits, generated) = if args.previews { previews(&args, selection.items) } else { (0, 0) };
    emit(args.generation, "done", vec![
        ("hits", Json::Int(hits)),
        ("generated", Json::Int(generated)),
        ("elapsed_ms", elapsed(started)),
    ]);
    ExitCode::SUCCESS
}

/// Previews for the selection (see `workers`), then the cache's prune. A
/// cancel ends the process here, without `done`.
fn previews(args: &Args, items: Vec<select::Item>) -> (i128, i128) {
    // Only from here does a cancel need cleaning up (temporaries in the
    // cache); until now SIGTERM's default action ends the scan at once.
    // SAFETY: the handler only stores to an atomic.
    unsafe { libc::signal(libc::SIGTERM, on_term as *const () as libc::sighandler_t) };
    let mut cache = Cache::with_budget(args.cache.clone(), args.cache_mib);
    cache.max_video_bytes = args.video_limit;
    cache.shared = shared::root();
    let cache = Arc::new(cache);
    let schedule = Schedule::new(items, Instant::now() + video::VIDEO_BATCH, args.video_previews, args.video_limit);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(MAX_WORKERS);
    let (mut hits, mut generated) = (0, 0);
    let outcome = workers::run(cache.clone(), Arc::new(schedule), workers, &TERMINATED, |preview| {
        if preview.hit { hits += 1 } else { generated += 1 }
        emit(args.generation, "preview", vec![
            ("id", Json::str(&preview.id)),
            ("uri", Json::str(compat::file_uri(&preview.path))),
        ]);
    });
    // A cancel after the last result, too, goes without pruning.
    if outcome == Outcome::Cancelled || TERMINATED.load(Ordering::SeqCst) {
        // Superseded: drop half-written previews and go; held until exit,
        // so no temporary is made after these are removed. FFmpeg children
        // die with the process (PR_SET_PDEATHSIG).
        let _held = cache.abandon();
        std::process::exit(0);
    }
    // Stuck decoders keep running until the process ends, after `done`.
    let _held = (outcome == Outcome::GaveUp).then(|| cache.give_up(Instant::now()));
    let _ = cache.prune();
    (hits, generated)
}
