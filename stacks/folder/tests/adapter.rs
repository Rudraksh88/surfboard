//! The adapter as the stack's QML runs it: a process, JSON lines, SIGTERM.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use image::{Rgb, RgbImage};
use serde_json::Value;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("surfboard-adapter-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn adapter() -> Command {
    Command::new(env!("CARGO_BIN_EXE_surfboard-stack-folder"))
}

fn lines(output: &[u8]) -> Vec<Value> {
    String::from_utf8_lossy(output).lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn photo(path: &Path) {
    RgbImage::from_pixel(40, 40, Rgb([200, 0, 0])).save(path).unwrap();
}

#[test]
fn one_run_selects_previews_and_prunes_with_its_budget() {
    let root = temp("run");
    let media = root.join("media");
    fs::create_dir_all(&media).unwrap();
    for i in 0..4 {
        photo(&media.join(format!("{i}.png")));
    }
    fs::write(media.join("notes.txt"), "x").unwrap();
    let output = adapter()
        .arg(&media)
        .args(["--cache", root.join("cache").to_str().unwrap(), "--cache-mib", "128", "--generation", "7"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let messages = lines(&output.stdout);
    assert_eq!(messages[0]["type"], "selection");
    assert_eq!(messages[0]["generation"], 7);
    assert_eq!(messages[0]["items"].as_array().unwrap().len(), 5);
    assert_eq!(messages[0]["matches"], 5);
    let previews: Vec<_> = messages.iter().filter(|m| m["type"] == "preview").collect();
    assert_eq!(previews.len(), 4);
    assert!(previews.iter().all(|m| m["id"].as_str().unwrap().starts_with("file://")
        && m["uri"].as_str().unwrap().ends_with(".png")));
    let done = messages.last().unwrap();
    assert_eq!((done["type"].as_str(), done["generated"].as_i64(), done["hits"].as_i64()), (Some("done"), Some(4), Some(0)));
    assert_eq!(fs::read_dir(root.join("cache")).unwrap().count(), 4);
    // The next opening reuses them.
    let again = lines(&adapter().arg(&media).args(["--cache", root.join("cache").to_str().unwrap()]).output().unwrap().stdout);
    assert_eq!(again.last().unwrap()["hits"], 4);
    let none = lines(&adapter().arg(&media).args(["--no-previews", "--cache", root.join("none").to_str().unwrap()])
        .output().unwrap().stdout);
    assert_eq!((none.len(), none[1]["hits"].as_i64()), (2, Some(0)));
    assert!(!root.join("none").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn missing_video_tools_cost_nothing_and_leave_no_markers() {
    let root = temp("tools");
    let media = root.join("media");
    fs::create_dir_all(&media).unwrap();
    for name in ["clip.mp4", "code.ts", "other.webm"] {
        fs::write(media.join(name), "").unwrap();
    }
    photo(&media.join("photo.png"));
    let empty = root.join("bin");
    fs::create_dir_all(&empty).unwrap();
    let output = adapter()
        .arg(&media)
        .args(["--cache", root.join("cache").to_str().unwrap()])
        .env("PATH", &empty)
        .output()
        .unwrap();
    let done = lines(&output.stdout).pop().unwrap();
    assert_eq!(done["generated"], 1);
    let skips = fs::read_dir(root.join("cache")).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "skip")).count();
    assert_eq!(skips, 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn cancel_kills_the_extractor_and_cleans_its_temporary() {
    let root = temp("cancel");
    let (media, tools) = (root.join("media"), root.join("tools"));
    fs::create_dir_all(&media).unwrap();
    fs::create_dir_all(&tools).unwrap();
    fs::write(media.join("clip.mp4"), b"fake video").unwrap();
    let pidfile = root.join("pid");
    let script = |name: &str, body: &str| {
        let path = tools.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    };
    script("ffprobe", r#"echo '{"streams":[{"width":160,"height":90,"duration":"3"}]}'"#);
    script("ffmpeg", &format!("echo $$ > '{}'\nexec sleep 60", pidfile.display()));
    let path = format!("{}:{}", tools.display(), std::env::var("PATH").unwrap());
    let mut child = adapter()
        .arg(&media)
        .args(["--cache", root.join("cache").to_str().unwrap()])
        .env("PATH", path)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while fs::read_to_string(&pidfile).map_or(true, |s| s.trim().is_empty()) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let pid: i32 = fs::read_to_string(&pidfile).unwrap().trim().parse().unwrap();
    unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
    let status = child.wait().unwrap();
    assert!(status.success(), "{status:?}");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(unsafe { libc::kill(pid, 0) }, -1, "the extractor outlived the adapter");
    assert_eq!(fs::read_dir(root.join("cache")).unwrap().count(), 0, "a temporary was left behind");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn cancel_during_the_scan_ends_it_at_once() {
    // Superseded while listing a large folder: nothing to clean up yet, so
    // SIGTERM's default action ends the scan instead of letting it finish.
    let root = temp("scan");
    let folder = root.join("large");
    fs::create_dir_all(&folder).unwrap();
    for i in 0..30_000 {
        fs::File::create(folder.join(format!("entry-{i:05}.txt"))).unwrap();
    }
    let mut child = adapter().arg(&folder).stdout(Stdio::piped()).spawn().unwrap();
    let fds = PathBuf::from(format!("/proc/{}/fd", child.id()));
    let listing = || {
        fs::read_dir(&fds).into_iter().flatten().flatten().any(|fd| fs::read_link(fd.path()).is_ok_and(|p| p == folder))
    };
    while !listing() {
        assert!(child.try_wait().unwrap().is_none(), "the scan ended before it was seen");
    }
    unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
    let output = child.wait_with_output().unwrap();
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(output.status.signal(), Some(libc::SIGTERM), "{:?}", output.status);
    assert!(output.stdout.is_empty(), "a superseded selection was sent");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unavailable_folders_and_bad_limits_explain_themselves() {
    let output = adapter().arg("/nonexistent-surfboard-folder").output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error = lines(&output.stdout).pop().unwrap();
    assert_eq!((error["type"].as_str(), error["message"].as_str()), (Some("error"), Some("This folder was moved or deleted.")));
    let output = adapter().args(["/tmp", "--limit", "51"]).output().unwrap();
    assert_eq!(lines(&output.stdout).pop().unwrap()["message"], "limit must be between 1 and 50");
    assert_eq!(adapter().args(["/tmp", "--cache-mib", "0"]).output().unwrap().status.code(), Some(2));
    assert_eq!(adapter().output().unwrap().status.code(), Some(2));
}
