//! Apps that quit right after they start (ROADMAP: desktop apps in stacks,
//! slice 6; docs/launch-early-exit.md). KIO counts a launch as done once its
//! process runs, so an app that died at once (KeePassXC, built against a newer
//! Qt, failing in the dynamic loader) looked like a click that did nothing.
//!
//! Both launchers report the PIDs of every launch that started: dock tiles
//! through `surfboard-klauncher`, stack launchers and their actions through
//! the stacks helper. KIO runs each launch as a transient
//! `app-<desktop id>@<uuid>.service`; this finds that unit by its main PID and
//! watches it for [`WINDOW`]. A non-zero exit inside it posts "*App* quit
//! right after it started" with the app's own last line from the journal,
//! unless another instance of the same app is still running (a single-instance
//! app handing off to it, as Albert does with exit 2). Exit 0, a signal (the
//! user, the session or the OOM killer stopped it) and a core dump (DrKonqi
//! reports crashes) stay quiet.
//!
//! The same watch ends the dock's launch bounce: a dock launch (the
//! companion's report names its desktop id) ends when its unit ends, however
//! it ended, and the dock hears `launchEnded` with that id
//! (docs/qml-dock-port.md, "Fix in the port"). Notification rules do not
//! change.
//!
//! Not covered: files a stack opens with their default app (KIO's
//! `OpenUrlJob` keeps its process to itself), D-Bus-activated apps and
//! anything else outside an `app-…@….service` (KIO's fallback runners), and
//! `Terminal=true` apps, whose terminal outlives the program.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use futures_lite::StreamExt;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use serde_json::Value;

/// How soon an exit counts as "right after it started", by the unit's own
/// start and exit timestamps.
const WINDOW: Duration = Duration::from_secs(10);
/// The watch outlasts the window a little: it starts once the launcher has
/// reported, a moment after the process did.
const WATCH: Duration = Duration::from_secs(11);
/// How long a dock launch is followed for its end: the longest launch
/// timeout a pin may set (src/pins.rs), and a little more.
const LAUNCH: Duration = Duration::from_secs(125);
/// The journal may not have taken the app's last line yet when the unit fails.
const JOURNAL_RETRY: Duration = Duration::from_millis(300);

const SYSTEMD: &str = "org.freedesktop.systemd1";
const MANAGER_PATH: &str = "/org/freedesktop/systemd1";
const MANAGER: &str = "org.freedesktop.systemd1.Manager";
const UNIT: &str = "org.freedesktop.systemd1.Unit";
const SERVICE: &str = "org.freedesktop.systemd1.Service";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const NO_UNIT_FOR_PID: &str = "org.freedesktop.systemd1.NoUnitForPID";
/// `ExecMainCode` for a normal exit (`si_code` `CLD_EXITED`), as opposed to
/// killed (2) or dumped (3).
const CLD_EXITED: i32 = 1;

type Post = Rc<dyn Fn(&str, &str)>;
type Bus = zbus::Connection;
type Ended = Rc<dyn Fn(&str)>;

thread_local! {
    static ENDED: RefCell<Option<Ended>> = const { RefCell::new(None) };
}

/// Who hears that a dock launch ended, by the desktop id it was launched as.
pub fn on_launch_end(ended: impl Fn(&str) + 'static) {
    ENDED.with(|slot| *slot.borrow_mut() = Some(Rc::new(ended)));
}

/// A dock launch ended without a process to watch (the launcher refused it).
pub fn launch_ended(id: &str) {
    if let Some(ended) = ENDED.with(|slot| slot.borrow().clone()) {
        ended(id);
    }
}

/// A launch the launcher reports as started: the app's name and its PIDs,
/// and the desktop id the dock launched it as.
#[derive(Debug, PartialEq)]
pub struct Launched {
    name: String,
    pids: Vec<u32>,
    id: Option<String>,
}

/// `{"event":"launched","name":…,"pids":[…]}` from either launcher, bounded.
pub fn launched(message: &Value) -> Option<Launched> {
    if message["event"] != "launched" {
        return None;
    }
    let name: String = message["name"].as_str()?.chars().take(200).collect();
    let pids: Vec<u32> = message["pids"]
        .as_array()?
        .iter()
        .filter_map(Value::as_u64)
        .filter(|&pid| pid > 1)
        .filter_map(|pid| u32::try_from(pid).ok())
        .take(16)
        .collect();
    let id = message["id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .map(|id| id.chars().take(256).collect());
    (!name.trim().is_empty() && !pids.is_empty()).then_some(Launched { name, pids, id })
}

/// Watch each process of a launch; main thread only.
pub fn watch(launch: Launched) {
    let Some(bus) = crate::notify::session_bus() else {
        eprintln!("[launch-watch] no session bus");
        return;
    };
    let post: Post = Rc::new(crate::notify::action_error);
    // A dock launch ends once every process it started has ended.
    let end = launch.id.map(|id| Rc::new(LaunchEnd { id, left: Cell::new(launch.pids.len()) }));
    for pid in launch.pids {
        crate::rt::spawn(watch_pid(
            bus.clone(),
            launch.name.clone(),
            pid,
            post.clone(),
            end.clone(),
        ));
    }
}

struct LaunchEnd {
    id: String,
    left: Cell<usize>,
}

impl LaunchEnd {
    fn process_ended(&self) {
        self.left.set(self.left.get().saturating_sub(1));
        if self.left.get() == 0 {
            launch_ended(&self.id);
        }
    }
}

async fn watch_pid(bus: Bus, name: String, pid: u32, post: Post, end: Option<Rc<LaunchEnd>>) {
    // systemd sends unit signals only once some client has subscribed.
    let _ = call(&bus, MANAGER_PATH, MANAGER, "Subscribe", &()).await;
    let unit = match unit_of(&bus, pid).await {
        Lookup::Found(unit) => unit,
        Lookup::Gone => {
            // Ended before it could be looked up (an exit 0 unloads its unit).
            if let Some(end) = &end {
                end.process_ended();
            }
            return;
        }
        Lookup::Foreign => return,
    };
    // Subscribed before the first read, so no change falls in between;
    // dropping the stream unsubscribes.
    let mut changes = match property_changes(&bus, &unit.path).await {
        Some(changes) => changes,
        None => return,
    };
    let deadline = Instant::now() + if end.is_some() { LAUNCH } else { WATCH };
    let exit = loop {
        match active_state(&bus, &unit.path).await.as_deref() {
            // Unloaded: it stopped and nothing kept the unit.
            None => {
                if let Some(end) = &end {
                    end.process_ended();
                }
                break None;
            }
            Some(state) if settled(state) => {
                if let Some(end) = &end {
                    end.process_ended();
                }
                break exit_of(&bus, &unit.path).await;
            }
            Some(_) => {}
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || !matches!(crate::rt::with_timeout(left, changes.next()).await, Ok(Some(_))) {
            break None;
        }
        // One read answers every change already queued.
        while let Some(Some(_)) = futures_lite::future::poll_once(changes.next()).await {}
    };
    drop(changes);
    let Some(exit) = exit else {
        return;
    };
    let ran = exit
        .ran
        .map_or_else(|| "?".to_owned(), |ran| format!("{} ms", ran.as_millis()));
    let Some(status) = quick_failure(&exit) else {
        if exit.result != "success" {
            eprintln!(
                "[launch-watch] {}: {} {} after {ran}, quiet",
                unit.name, exit.result, exit.status
            );
        }
        return;
    };
    if another_instance_runs(&bus, &unit.name).await {
        eprintln!(
            "[launch-watch] {}: exit {status} after {ran}, another instance runs, quiet",
            unit.name
        );
        return;
    }
    eprintln!("[launch-watch] {}: exit {status} after {ran}", unit.name);
    let body = match journal_reason(&unit.name).await {
        Some(reason) => reason,
        None => format!("It exited with status {status}."),
    };
    post(&format!("{name} quit right after it started"), &body);
}

struct Unit {
    name: String,
    path: String,
}

enum Lookup {
    Found(Unit),
    /// The process has ended and its unit with it.
    Gone,
    /// Not a KIO launch unit: nothing to watch.
    Foreign,
}

/// The launch's unit, by its main PID. A process that is already gone has
/// no unit to look up; a failed unit stays loaded, so it is found among
/// those (an exit 0 unit may be gone, and is quiet anyway).
async fn unit_of(bus: &Bus, pid: u32) -> Lookup {
    let reply = call(bus, MANAGER_PATH, MANAGER, "GetUnitByPID", &(pid,)).await;
    let path = match reply {
        Ok(reply) => reply.body().deserialize::<OwnedObjectPath>().ok().map(|path| path.to_string()),
        // Only systemd saying so means the process is gone; no systemd on
        // the bus (or any other failure) leaves the launch unknown.
        Err(zbus::Error::MethodError(error, _, _)) if error.as_str() == NO_UNIT_FOR_PID => {
            return exited_unit(bus, pid).await.map_or(Lookup::Gone, Lookup::Found);
        }
        Err(_) => None,
    };
    let Some(path) = path else {
        return Lookup::Foreign;
    };
    let Some(name) = property(bus, &path, UNIT, "Id").await.and_then(|id| String::try_from(id).ok()) else {
        return Lookup::Foreign;
    };
    if launch_unit(&name) { Lookup::Found(Unit { name, path }) } else { Lookup::Foreign }
}

async fn exited_unit(bus: &Bus, pid: u32) -> Option<Unit> {
    for (name, path) in app_units(bus, &["failed"]).await {
        if !launch_unit(&name) {
            continue;
        }
        let main = property(bus, &path, SERVICE, "ExecMainPID").await.and_then(|value| u32::try_from(value).ok());
        if main == Some(pid) {
            return Some(Unit { name, path });
        }
    }
    None
}

/// One row of `ListUnitsByPatterns`.
type UnitRow = (String, String, String, String, String, String, OwnedObjectPath, u32, String, OwnedObjectPath);

/// Loaded `app-*.service` units in one of `states`, by name and object path.
async fn app_units(bus: &Bus, states: &[&str]) -> Vec<(String, String)> {
    let Ok(reply) = call(bus, MANAGER_PATH, MANAGER, "ListUnitsByPatterns", &(states, ["app-*.service"])).await else {
        return Vec::new();
    };
    reply
        .body()
        .deserialize::<Vec<UnitRow>>()
        .map(|rows| rows.into_iter().map(|row| (row.0, row.6.to_string())).collect())
        .unwrap_or_default()
}

async fn active_state(bus: &Bus, path: &str) -> Option<String> {
    String::try_from(property(bus, path, UNIT, "ActiveState").await?).ok()
}

async fn exit_of(bus: &Bus, path: &str) -> Option<Exit> {
    let reply = call(bus, path, PROPERTIES, "GetAll", &(SERVICE,)).await.ok()?;
    let properties: std::collections::HashMap<String, OwnedValue> = reply.body().deserialize().ok()?;
    exit_from(&properties)
}

/// A service's exit from its `GetAll` properties.
fn exit_from(properties: &std::collections::HashMap<String, OwnedValue>) -> Option<Exit> {
    fn get<T: TryFrom<OwnedValue>>(properties: &std::collections::HashMap<String, OwnedValue>, key: &str) -> Option<T> {
        properties.get(key)?.try_clone().ok().and_then(|value| T::try_from(value).ok())
    }
    let start = get::<u64>(properties, "ExecMainStartTimestampMonotonic").unwrap_or(0);
    let exit = get::<u64>(properties, "ExecMainExitTimestampMonotonic").unwrap_or(0);
    Some(Exit {
        result: get::<String>(properties, "Result")?,
        code: get::<i32>(properties, "ExecMainCode")?,
        status: get::<i32>(properties, "ExecMainStatus")?,
        ran: (start > 0 && exit >= start).then(|| Duration::from_micros(exit - start)),
    })
}

async fn another_instance_runs(bus: &Bus, unit: &str) -> bool {
    let running = app_units(bus, &["active", "activating", "reloading"]).await;
    sibling_running(unit, running.iter().map(|(name, _)| name.as_str()))
}

/// The app's last line in its unit's journal, cleaned for a notification.
async fn journal_reason(unit: &str) -> Option<String> {
    for attempt in 0..2 {
        if attempt > 0 {
            crate::rt::sleep(JOURNAL_RETRY).await;
        }
        if let Some(reason) = journal_tail(unit).await.as_deref().and_then(reason) {
            return Some(reason);
        }
    }
    None
}

async fn journal_tail(unit: &str) -> Option<String> {
    // Only the unit's own processes: systemd's lines about it carry the
    // manager's unit in this field.
    let filter = format!("_SYSTEMD_USER_UNIT={unit}");
    let output = crate::rt::unblock(move || {
        std::process::Command::new("journalctl")
            .args(["--user", "--quiet", "--no-pager", "--output=cat", "--lines=5", &filter])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
    })
    .await?
    .ok()?;
    String::from_utf8(output.stdout).ok()
}

/// PropertiesChanged from systemd for the unit at `path`.
async fn property_changes(bus: &Bus, path: &str) -> Option<zbus::MessageStream> {
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(SYSTEMD)
        .ok()?
        .interface(PROPERTIES)
        .ok()?
        .member("PropertiesChanged")
        .ok()?
        .path(path.to_string())
        .ok()?
        .build();
    zbus::MessageStream::for_match_rule(rule, bus, None).await.ok()
}

async fn property(bus: &Bus, path: &str, interface: &str, name: &str) -> Option<OwnedValue> {
    let reply = call(bus, path, PROPERTIES, "Get", &(interface, name)).await.ok()?;
    reply.body().deserialize::<OwnedValue>().ok()
}

/// A systemd method call, given up after 5 s as GIO's call was.
async fn call<B>(bus: &Bus, path: &str, interface: &str, method: &str, body: &B) -> zbus::Result<zbus::Message>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    let reply = bus.call_method(Some(SYSTEMD), path, Some(interface), method, body);
    crate::rt::with_timeout(Duration::from_millis(5000), reply)
        .await
        .unwrap_or_else(|_| Err(zbus::Error::Failure("timed out".into())))
}

/// How a launch unit's main process ended.
#[derive(Debug)]
struct Exit {
    /// The unit's `Result`: "exit-code" for a non-zero exit, "signal",
    /// "core-dump", "oom-kill"…
    result: String,
    code: i32,
    /// The exit code, or the signal for a process killed or dumped.
    status: i32,
    /// From the process's start to its exit, when systemd has both.
    ran: Option<Duration>,
}

/// KIO's launches: `app-<desktop id>@<uuid>.service`. (Autostarted apps are
/// `@autostart`, and only ever match as the running sibling.)
fn launch_unit(name: &str) -> bool {
    name.starts_with("app-") && name.ends_with(".service") && name.contains('@')
}

/// The unit has stopped (an exit 0 ends `inactive`, a failure `failed`).
fn settled(active_state: &str) -> bool {
    matches!(active_state, "inactive" | "failed")
}

/// The exit status of a launch that failed inside the window, if it did.
fn quick_failure(exit: &Exit) -> Option<i32> {
    let quick = exit.ran.is_none_or(|ran| ran <= WINDOW);
    (exit.result == "exit-code" && exit.code == CLD_EXITED && exit.status != 0 && quick)
        .then_some(exit.status)
}

/// Whether another instance of the unit's app still runs: units share
/// everything up to the `@` (KIO's launches, the autostarted copy).
fn sibling_running<'a>(unit: &str, running: impl IntoIterator<Item = &'a str>) -> bool {
    let Some(at) = unit.find('@') else {
        return false;
    };
    let prefix = &unit[..=at];
    running
        .into_iter()
        .any(|other| other != unit && other.starts_with(prefix))
}

/// The last line with text, without terminal colours or control characters,
/// bounded.
fn reason(output: &str) -> Option<String> {
    let line = output
        .lines()
        .map(plain)
        .filter(|line| !line.is_empty())
        .next_back()?;
    let mut bounded: String = line.chars().take(300).collect();
    if bounded.len() < line.len() {
        bounded.push('…');
    }
    Some(bounded)
}

fn plain(line: &str) -> String {
    let mut text = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            // A CSI sequence ends at its final byte; other escapes are one
            // character long.
            '\u{1b}' => {
                if chars.next() == Some('[') {
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
            }
            '\t' => text.push(' '),
            c if c.is_control() => {}
            c => text.push(c),
        }
    }
    text.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn exit(result: &str, code: i32, status: i32, ran_ms: Option<u64>) -> Exit {
        Exit {
            result: result.into(),
            code,
            status,
            ran: ran_ms.map(Duration::from_millis),
        }
    }

    #[test]
    fn only_a_quick_non_zero_exit_counts() {
        // KeePassXC: the loader failed (127), then a missing Qt symbol (1).
        assert_eq!(
            quick_failure(&exit("exit-code", CLD_EXITED, 127, Some(4))),
            Some(127)
        );
        assert_eq!(
            quick_failure(&exit("exit-code", CLD_EXITED, 1, Some(20))),
            Some(1)
        );
        assert_eq!(
            quick_failure(&exit("exit-code", CLD_EXITED, 1, Some(10_000))),
            Some(1)
        );
        assert_eq!(
            quick_failure(&exit("exit-code", CLD_EXITED, 2, None)),
            Some(2)
        );
        // Later than the window: it ran.
        assert_eq!(
            quick_failure(&exit("exit-code", CLD_EXITED, 1, Some(10_001))),
            None
        );
        // Exit 0, a hand-off to a running copy or a quick quit.
        assert_eq!(
            quick_failure(&exit("success", CLD_EXITED, 0, Some(5))),
            None
        );
        // Stopped by a signal, killed by the OOM killer, a crash for DrKonqi.
        assert_eq!(quick_failure(&exit("signal", 2, 15, Some(500))), None);
        assert_eq!(quick_failure(&exit("oom-kill", 2, 9, Some(500))), None);
        assert_eq!(quick_failure(&exit("core-dump", 3, 6, Some(500))), None);
    }

    #[test]
    fn a_unit_settles_once_it_stopped() {
        for state in ["active", "activating", "deactivating", "reloading"] {
            assert!(!settled(state), "{state}");
        }
        assert!(settled("inactive"));
        assert!(settled("failed"));
    }

    #[test]
    fn only_kio_launch_units_are_watched() {
        assert!(launch_unit(
            "app-org.keepassxc.KeePassXC@232ff7ee9b2a4ca483d906714c7f03e6.service"
        ));
        assert!(launch_unit(
            r"app-brave\x2dorigin@9f7f147ff3704f138b691506df84477a.service"
        ));
        assert!(!launch_unit("app-org.kde.konsole-12345.scope"));
        assert!(!launch_unit("dbus-:1.2-org.kde.kded6@0.service"));
        assert!(!launch_unit("plasma-plasmashell.service"));
    }

    #[test]
    fn a_running_copy_of_the_same_app_is_a_sibling() {
        let failed = "app-albert@232e199d277345d7853c78031aabeab6.service";
        assert!(sibling_running(failed, ["app-albert@autostart.service"]));
        assert!(sibling_running(
            failed,
            ["app-albert@0d2b5e11a9a94e8c9f1fd0d5f5e5e0aa.service"]
        ));
        assert!(!sibling_running(failed, [failed]));
        assert!(!sibling_running(
            failed,
            ["app-albert2@autostart.service", "app-alber@x.service"]
        ));
        assert!(!sibling_running(
            "app-org.keepassxc.KeePassXC@1.service",
            Vec::<&str>::new()
        ));
    }

    #[test]
    fn the_reason_is_the_last_line_cleaned() {
        assert_eq!(
            reason("/usr/bin/keepassxc: /usr/lib/libQt6Core.so.6: version `Qt_6.12' not found (required by /usr/bin/keepassxc)\n").as_deref(),
            Some("/usr/bin/keepassxc: /usr/lib/libQt6Core.so.6: version `Qt_6.12' not found (required by /usr/bin/keepassxc)")
        );
        assert_eq!(
            reason("08:55:52 \u{1b}[32m[info:albert]\u{1b}[0m There is another instance of albert running.\n").as_deref(),
            Some("08:55:52 [info:albert] There is another instance of albert running.")
        );
        assert_eq!(
            reason("Traceback (most recent call last):\n  File \"<frozen runpy>\"\nModuleNotFoundError: No module named 'gi'\n\n  \n").as_deref(),
            Some("ModuleNotFoundError: No module named 'gi'")
        );
        assert_eq!(
            reason("a < b && c > d\tend").as_deref(),
            Some("a < b && c > d end")
        );
        assert_eq!(reason("\n \u{1b}[0m\n"), None);
        assert_eq!(reason(""), None);
        let long = reason(&"é".repeat(400)).unwrap();
        assert_eq!(long.chars().count(), 301);
        assert!(long.ends_with('…'));
    }

    #[test]
    fn launch_reports_are_bounded_and_need_a_name_and_a_pid() {
        assert_eq!(
            launched(
                &json!({"event":"launched", "id":"org.keepassxc.KeePassXC", "name":"KeePassXC", "pids":[526669]})
            ),
            Some(Launched {
                name: "KeePassXC".into(),
                pids: vec![526669],
                id: Some("org.keepassxc.KeePassXC".into()),
            })
        );
        // Stack launches carry no id: nothing in the dock to end.
        assert_eq!(launched(&json!({"event":"launched", "name":"App", "pids":[42]})).unwrap().id, None);
        let many: Vec<u64> = (2..100).collect();
        let bounded =
            launched(&json!({"event":"launched", "name":"n".repeat(500), "pids":many})).unwrap();
        assert_eq!(bounded.name.chars().count(), 200);
        assert_eq!(bounded.pids.len(), 16);
        // Nothing to watch: no process, init, not a PID.
        assert_eq!(
            launched(&json!({"event":"launched", "name":"App", "pids":[]})),
            None
        );
        assert_eq!(
            launched(
                &json!({"event":"launched", "name":"App", "pids":[0, 1, -5, "7", 4294967296u64]})
            ),
            None
        );
        assert_eq!(
            launched(&json!({"event":"launched", "name":" ", "pids":[42]})),
            None
        );
        assert_eq!(launched(&json!({"event":"launched", "pids":[42]})), None);
        assert_eq!(
            launched(&json!({"event":"failed", "name":"App", "pids":[42]})),
            None
        );
    }

    /// Start `script` as KIO would start an app (a transient service in
    /// app.slice) and return its unit and main PID.
    fn start(app: &str, script: &str) -> (String, u32) {
        use std::process::Command;
        let unit = format!(
            "app-{app}@{}.service",
            std::fs::read_to_string("/proc/sys/kernel/random/uuid").unwrap().trim().replace('-', "")
        );
        let started = Command::new("systemd-run")
            .args([
                "--user",
                "--quiet",
                "--unit",
                &unit,
                "-p",
                "Type=simple",
                "-p",
                "ExitType=cgroup",
            ])
            .args(["-p", "Slice=app.slice", "--", "sh", "-c", script])
            .status()
            .unwrap();
        assert!(started.success(), "systemd-run {unit}");
        let pid = Command::new("systemctl")
            .args(["--user", "show", "--property=ExecMainPID", "--value", &unit])
            .output()
            .unwrap();
        (
            unit,
            String::from_utf8_lossy(&pid.stdout).trim().parse().unwrap(),
        )
    }

    /// On the real user manager: `cargo test -- --ignored real_launch_units`.
    /// Leaves nothing behind (its units are stopped and reset). Takes about
    /// 30 s: every launch must also report its end, the longest included.
    #[test]
    #[ignore = "starts transient units on the real user manager"]
    fn real_launch_units() {
        use std::cell::RefCell;
        let cases = [
            (
                "surfboardprobe-loader",
                "echo 'probe: error while loading shared libraries: libprobe.so.1' >&2; exit 127",
                true,
            ),
            ("surfboardprobe-silent", "exit 1", true),
            // Alive long enough for its PID to be read (the launcher reports
            // real PIDs; an instant clean end leaves the probe PID 0).
            ("surfboardprobe-clean", "sleep 0.5; exit 0", false),
            (
                "surfboardprobe-handoff",
                "echo 'another instance is running' >&2; exit 2",
                false,
            ),
            (
                "surfboardprobe-late",
                "sleep 10.5; echo late >&2; exit 1",
                false,
            ),
            ("surfboardprobe-stopped", "sleep 0.5; kill -TERM $$", false),
            ("surfboardprobe-running", "sleep 30", false),
        ];
        let (sibling, _) = start("surfboardprobe-handoff", "sleep 30");
        let ended = Rc::new(RefCell::new(Vec::<String>::new()));
        {
            let ended = ended.clone();
            on_launch_end(move |id| ended.borrow_mut().push(id.to_owned()));
        }
        let bus = crate::notify::session_bus().unwrap();
        let results = Rc::new(RefCell::new(Vec::new()));
        let finished = Rc::new(Cell::new(0usize));
        {
            let (results, done) = (results.clone(), finished.clone());
            crate::rt::test::run_until(
                Duration::from_secs(150),
                move || {
                    for (app, script, _) in cases {
                        let posts = Rc::new(RefCell::new(Vec::<(String, String)>::new()));
                        let sink = posts.clone();
                        let post: Post = Rc::new(move |summary: &str, body: &str| {
                            sink.borrow_mut().push((summary.to_owned(), body.to_owned()));
                        });
                        let (unit, pid) = start(app, script);
                        let end = Rc::new(LaunchEnd { id: app.to_owned(), left: Cell::new(1) });
                        results.borrow_mut().push((app, unit, posts));
                        let (bus, done) = (bus.clone(), done.clone());
                        crate::rt::spawn(async move {
                            watch_pid(bus, app.to_owned(), pid, post, Some(end)).await;
                            done.set(done.get() + 1);
                        });
                    }
                },
                move || finished.get() == cases.len(),
            );
        }
        let posted: Vec<(&str, String, Vec<(String, String)>)> =
            results.take().into_iter().map(|(app, unit, posts)| (app, unit, posts.take())).collect();
        let units: Vec<&str> = posted
            .iter()
            .map(|(_, unit, _)| unit.as_str())
            .chain([sibling.as_str()])
            .collect();
        for verb in ["stop", "reset-failed"] {
            let _ = std::process::Command::new("systemctl")
                .args(["--user", verb])
                .args(&units)
                .stderr(std::process::Stdio::null())
                .status();
        }
        for ((app, _, posts), (_, _, notifies)) in posted.iter().zip(cases) {
            assert_eq!(posts.len(), usize::from(notifies), "{app}: {posts:?}");
        }
        assert_eq!(
            posted[0].2[0],
            (
                "surfboardprobe-loader quit right after it started".to_owned(),
                "probe: error while loading shared libraries: libprobe.so.1".to_owned()
            )
        );
        assert_eq!(posted[1].2[0].1, "It exited with status 1.");
        // Every launch ended, however it ended, and each once.
        let mut ended = ended.take();
        ended.sort();
        let mut apps: Vec<String> = cases.iter().map(|(app, _, _)| (*app).to_owned()).collect();
        apps.sort();
        assert_eq!(ended, apps);
    }
}
