//! Bounded, cancellable extraction of one local video frame with FFmpeg.

use std::ffi::OsStr;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const MAX_VIDEO_BYTES: u64 = 500_000_000;
pub const MAX_VIDEO_PIXELS: u64 = 40_000_000;
pub const VIDEO_TIMEOUT: Duration = Duration::from_secs(4);
pub const VIDEO_BATCH: Duration = Duration::from_secs(20);

/// Video sources above `max_bytes` keep their icon; None has no limit.
pub fn within_limit(size: u64, max_bytes: Option<u64>) -> bool {
    max_bytes.is_none_or(|max| size <= max)
}

pub fn tools_available() -> bool {
    ["ffmpeg", "ffprobe"].iter().all(|tool| on_path(tool))
}

fn on_path(tool: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| {
            std::fs::metadata(dir.join(tool)).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}

/// Run `command` until `deadline`. Its stdout when `capture`, else empty;
/// None on failure or timeout (the child is killed and reaped). The child
/// also dies with this process: a cancelled run leaves no extractor behind.
pub fn run<S: AsRef<OsStr>>(command: &[S], deadline: Instant, capture: bool) -> Option<Vec<u8>> {
    if Instant::now() >= deadline {
        return None;
    }
    let (program, args) = command.split_first()?;
    let mut builder = Command::new(program);
    builder
        .args(args)
        .stdin(Stdio::null())
        .stdout(if capture { Stdio::piped() } else { Stdio::null() })
        .stderr(Stdio::null());
    // An adapter that died between the fork and prctl would leave the child
    // an orphan with nothing to kill it: it then goes before exec.
    let parent = std::process::id() as libc::pid_t;
    // SAFETY: prctl and getppid are async-signal-safe and touch no memory of ours.
    unsafe {
        builder.pre_exec(move || {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            if libc::getppid() != parent {
                return Err(std::io::Error::from_raw_os_error(libc::ESRCH));
            }
            Ok(())
        });
    }
    let mut child = builder.spawn().ok()?;
    let reader = child.stdout.take().map(|mut out| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = out.read_to_end(&mut bytes);
            bytes
        })
    });
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let output = reader.and_then(|r| r.join().ok()).unwrap_or_default();
    status.filter(|s| s.success()).map(|_| output)
}

/// Where to take the frame from, per the probe: 10% in, at most 30 s; None
/// when there is no video stream or its frames are too large to decode.
pub fn seek_for(probe: &serde_json::Value) -> Option<f64> {
    let stream = probe.get("streams")?.as_array()?.first()?;
    let dimension = |key| stream.get(key).and_then(|v| v.as_u64()).unwrap_or(0);
    let (width, height) = (dimension("width"), dimension("height"));
    if width.min(height) == 0 || width * height > MAX_VIDEO_PIXELS {
        return None;
    }
    let durations = [stream.get("duration"), probe.get("format").and_then(|f| f.get("duration"))];
    let seconds = durations.into_iter().flatten().find_map(|d| {
        let value = d.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| d.as_f64())?;
        (value.is_finite() && value > 0.0).then_some(value)
    });
    Some(seconds.map_or(0.0, |s| (s * 0.1).min(30.0)))
}

fn words<'a>(list: &[&'a str]) -> Vec<&'a OsStr> {
    list.iter().map(|s| OsStr::new(*s)).collect()
}

/// Write one PNG frame of `source` at most `edge` square; missing tools,
/// malformed files and slow decoders fall back to the icon.
pub fn extract_frame(source: &Path, destination: &Path, edge: u32, timeout: Duration, max_bytes: Option<u64>) -> bool {
    let deadline = Instant::now() + timeout;
    let Ok(meta) = std::fs::metadata(source) else { return false };
    if !within_limit(meta.len(), max_bytes) {
        return false;
    }
    let (source, destination) = (source.as_os_str(), destination.as_os_str());
    let mut probe = words(&[
        "ffprobe", "-v", "error", "-protocol_whitelist", "file", "-probesize", "4194304",
        "-analyzeduration", "2000000", "-select_streams", "V:0", "-show_entries",
        "stream=width,height,duration:format=duration", "-of", "json",
    ]);
    probe.push(source);
    let Some(probe) = run(
        &probe,
        deadline,
        true,
    ) else {
        return false;
    };
    let Some(seek) = serde_json::from_slice(&probe).ok().and_then(|p| seek_for(&p)) else {
        return false;
    };
    // Like thumbfast's fast seek, a nearby keyframe rather than decoding
    // forward to the exact time; passthrough timestamps keep that frame.
    // Autorotation and square-pixel scaling preserve the display aspect.
    let seek = crate::compat::py_float(seek);
    let scale = format!("scale={edge}:{edge}:force_original_aspect_ratio=decrease:reset_sar=1:flags=fast_bilinear");
    let mut command = words(&[
        "ffmpeg", "-v", "error", "-nostdin", "-y", "-threads", "1", "-filter_threads", "1",
        "-protocol_whitelist", "file", "-probesize", "4194304", "-analyzeduration", "2000000",
        "-ss", &seek, "-noaccurate_seek", "-skip_loop_filter", "all", "-flags2", "+fast",
        "-skip_frame", "nokey", "-i",
    ]);
    command.push(source);
    command.extend(words(&[
        "-map", "0:V:0", "-an", "-sn", "-dn", "-frames:v", "1", "-vf", &scale, "-threads", "1",
        "-c:v", "png", "-f", "image2", "-update", "1", "-fps_mode", "passthrough",
    ]));
    command.push(destination);
    let decoded = run(&command, deadline, false);
    decoded.is_some() && std::fs::metadata(destination).is_ok_and(|m| m.len() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn probe_decides_before_any_decoding() {
        assert_eq!(seek_for(&json!({"streams": []})), None, "audio only");
        assert_eq!(seek_for(&json!({"streams": [{"width": 10000, "height": 10000}]})), None, "too large");
        assert_eq!(seek_for(&json!({"streams": [{"width": 160, "height": 90, "duration": "3"}]})), Some(0.1 * 3.0));
        assert_eq!(seek_for(&json!({"streams": [{"width": 160, "height": 90}], "format": {"duration": "900"}})), Some(30.0));
        assert_eq!(seek_for(&json!({"streams": [{"width": 160, "height": 90, "duration": "N/A"}]})), Some(0.0));
    }

    #[test]
    fn size_limit_refuses_before_probing() {
        let dir = std::env::temp_dir().join(format!("surfboard-video-limit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("clip.mp4");
        std::fs::File::create(&source).unwrap().set_len(MAX_VIDEO_BYTES + 1).unwrap();
        let started = Instant::now();
        assert!(!extract_frame(&source, &dir.join("frame.png"), 256, VIDEO_TIMEOUT, Some(MAX_VIDEO_BYTES)));
        assert!(started.elapsed() < Duration::from_millis(50), "refused without running ffprobe");
        assert!(within_limit(MAX_VIDEO_BYTES, Some(MAX_VIDEO_BYTES)));
        assert!(within_limit(u64::MAX, None));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn timeout_kills_and_reaps_the_child() {
        let started = Instant::now();
        assert_eq!(run(&["sleep", "60"], Instant::now() + Duration::from_millis(50), false), None);
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(run(&["sh", "-c", "printf ok"], Instant::now() + Duration::from_secs(5), true), Some(b"ok".to_vec()));
        assert_eq!(run(&["sh", "-c", "exit 3"], Instant::now() + Duration::from_secs(5), true), None);
        assert_eq!(run(&["/nonexistent-surfboard-tool"], Instant::now() + Duration::from_secs(5), false), None);
    }
}
