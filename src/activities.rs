//! Plasma activities for the icon menu's "Show in Activities" (as KWin's
//! titlebar menu has it): the running activities' ids, names and icons, and
//! the current one, from kactivitymanagerd on the session bus. Which
//! activities a window is on comes with the window (org_kde_plasma_window
//! activity events, src/wl.rs); moving it is a window request (src/bridge.rs).
//!
//! A session-bus thread reads the list once, then again on every signal the
//! activity manager sends (added, removed, renamed, started, stopped, current
//! changed; all rare) and when the manager's bus name changes owner. Every
//! read streams a full snapshot; the main thread pushes it only when its JSON
//! differs (`window.__dock.setActivities`).

use async_channel::Sender;
use zbus::blocking::fdo::DBusProxy;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::MatchRule;

const SERVICE: &str = "org.kde.ActivityManager";
const PATH: &str = "/ActivityManager/Activities";
const IFACE: &str = "org.kde.ActivityManager.Activities";
/// KActivities::Info::Running.
const RUNNING: i32 = 2;

/// One running activity, as shipped to the frontend (setActivities).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Activity {
    pub id: String,
    pub name: String,
    /// An icon theme name; empty when the activity has none.
    pub icon: String,
    pub current: bool,
}

/// Spawn the watcher thread. Without a session bus or activity manager the
/// list stays empty and the menu shows no activities.
pub fn spawn(tx: Sender<Vec<Activity>>) {
    std::thread::spawn(move || {
        if let Err(e) = run(tx) {
            eprintln!("[activities] watcher stopped: {e}");
        }
    });
}

fn run(tx: Sender<Vec<Activity>>) -> zbus::Result<()> {
    let conn = Connection::session()?;
    let dbus = DBusProxy::new(&conn)?;
    // Subscribe before the first read, so a change during it is not missed.
    dbus.add_match_rule(
        MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(IFACE)?
            .path(PATH)?
            .build(),
    )?;
    dbus.add_match_rule(
        MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.freedesktop.DBus")?
            .member("NameOwnerChanged")?
            .arg(0, SERVICE)?
            .build(),
    )?;
    let messages = MessageIterator::from(&conn);
    send(&tx, read(&conn))?;
    for msg in messages {
        let Ok(msg) = msg else { continue };
        let header = msg.header();
        if header.primary().msg_type() != zbus::message::Type::Signal {
            continue;
        }
        let ours = header.interface().is_some_and(|i| i.as_str() == IFACE)
            || (header.member().is_some_and(|m| m.as_str() == "NameOwnerChanged")
                && msg.body().deserialize::<(String, String, String)>().is_ok_and(|(name, _, _)| name == SERVICE));
        if ours {
            send(&tx, read(&conn))?;
        }
    }
    Ok(())
}

fn send(tx: &Sender<Vec<Activity>>, activities: Vec<Activity>) -> zbus::Result<()> {
    tx.send_blocking(activities)
        .map_err(|_| zbus::Error::Failure("dock shutting down".into()))
}

/// The running activities in the manager's order; empty when it is not
/// running or answers something else.
fn read(conn: &Connection) -> Vec<Activity> {
    let Ok(proxy) = Proxy::new(conn, SERVICE, PATH, IFACE) else {
        return Vec::new();
    };
    let current: String = proxy.call("CurrentActivity", &()).unwrap_or_default();
    let Ok(reply) = proxy.call_method("ListActivitiesWithInformation", &()) else {
        return Vec::new();
    };
    let body = reply.body();
    // (id, name, description, icon, state); Plasma 6.8 introspects a sixth
    // field it does not send. Take either.
    let rows: Vec<(String, String, String, i32)> = if let Ok(rows) =
        body.deserialize::<Vec<(String, String, String, String, i32)>>()
    {
        rows.into_iter().map(|(id, name, _, icon, state)| (id, name, icon, state)).collect()
    } else if let Ok(rows) = body.deserialize::<Vec<(String, String, String, String, i32, i32)>>() {
        rows.into_iter().map(|(id, name, _, icon, state, _)| (id, name, icon, state)).collect()
    } else {
        return Vec::new();
    };
    running(rows, &current)
}

fn running(rows: Vec<(String, String, String, i32)>, current: &str) -> Vec<Activity> {
    rows.into_iter()
        .filter(|(_, _, _, state)| *state == RUNNING)
        .map(|(id, name, icon, _)| Activity { current: id == current, id, name, icon })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The session's activity manager, read as the watcher does (ignored:
    /// needs a Plasma session). `cargo test live_activities -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_activities() {
        let list = read(&Connection::session().unwrap());
        println!("{list:#?}");
        assert!(!list.is_empty(), "no running activity read");
        assert_eq!(list.iter().filter(|a| a.current).count(), 1);
    }

    #[test]
    fn only_running_activities_are_listed_and_the_current_one_is_marked() {
        let row = |id: &str, state| (id.to_string(), format!("Name {id}"), format!("icon-{id}"), state);
        let list = running(vec![row("a", 2), row("b", 4), row("c", 2)], "c");
        assert_eq!(
            list,
            vec![
                Activity { id: "a".into(), name: "Name a".into(), icon: "icon-a".into(), current: false },
                Activity { id: "c".into(), name: "Name c".into(), icon: "icon-c".into(), current: true },
            ]
        );
    }
}
