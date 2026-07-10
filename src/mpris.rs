//! MPRIS media-player watcher (context-menu slice 3, docs/context-menu.md).
//!
//! A session-bus thread tracks `org.mpris.MediaPlayer2.*` names and caches the
//! fields the menu needs (Identity / DesktopEntry / PID / PlaybackStatus /
//! Can*). Every change streams a full player snapshot to the GTK main thread,
//! which pushes it to the frontend (`window.__dock.setPlayers`); the frontend
//! matches players to tiles at menu-open time. Verbs picked from the menu come
//! back through `bridge::Command::Mpris` and are dispatched off-main-thread.

use std::collections::{BTreeMap, HashMap};

use async_channel::Sender;
use zbus::blocking::fdo::DBusProxy;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::names::BusName;
use zbus::zvariant::OwnedValue;
use zbus::MatchRule;

const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";
const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";
const ROOT_IFACE: &str = "org.mpris.MediaPlayer2";
const PLAYER_IFACE: &str = "org.mpris.MediaPlayer2.Player";
const PROPS_IFACE: &str = "org.freedesktop.DBus.Properties";

/// One live media player, as shipped to the frontend (setPlayers).
#[derive(Clone, PartialEq, serde::Serialize)]
pub struct Player {
    pub bus_name: String,
    pub identity: String,
    pub desktop_entry: String,
    pub pid: Option<u32>,
    /// PlaybackStatus: "Playing" | "Paused" | "Stopped".
    pub status: String,
    pub can_control: bool,
    pub can_play: bool,
    pub can_pause: bool,
    pub can_stop: bool,
    pub can_go_previous: bool,
    pub can_go_next: bool,
    pub can_quit: bool,
    pub can_raise: bool,
}

/// Connect to the session bus (once, at startup). None = no bus; the dock runs
/// without media sections and Mpris commands are ignored.
pub fn connect() -> Option<Connection> {
    match Connection::session() {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("[mpris] no session bus: {e}");
            None
        }
    }
}

/// Fire a verb at a player (menu pick). Runs on its own thread: a stuck player
/// must never stall the GTK loop, and picks are rare.
pub fn dispatch(conn: Option<&Connection>, player: &str, verb: &str) {
    let Some(conn) = conn else {
        eprintln!("[mpris] no session bus; dropping {verb} for {player}");
        return;
    };
    // ids come from our own menu spec, but never relay arbitrary bus names
    if !player.starts_with(MPRIS_PREFIX) {
        eprintln!("[mpris] refusing non-mpris bus name {player:?}");
        return;
    }
    let method = match verb {
        "previous" => "Previous",
        "playpause" => "PlayPause",
        "next" => "Next",
        "stop" => "Stop",
        other => {
            eprintln!("[mpris] unknown verb {other:?}");
            return;
        }
    };
    let conn = conn.clone();
    let player = player.to_string();
    std::thread::spawn(move || {
        let proxy = Proxy::new(&conn, player.as_str(), MPRIS_PATH, PLAYER_IFACE);
        let result = proxy.and_then(|p| p.call::<_, _, ()>(method, &()));
        if let Err(e) = result {
            eprintln!("[mpris] {method} on {player}: {e}");
        }
    });
}

/// Spawn the watcher thread. Streams a full sorted snapshot on every change;
/// the receiver (main thread) dedupes by comparing serialized JSON.
pub fn spawn(conn: Connection, tx: Sender<Vec<Player>>) {
    std::thread::spawn(move || {
        if let Err(e) = run(conn, tx) {
            eprintln!("[mpris] watcher stopped: {e}");
        }
    });
}

/// Headless probe (`--check-mpris`): enumerate the players once, no watching.
pub fn check() -> zbus::Result<Vec<Player>> {
    let conn = Connection::session()?;
    let dbus = DBusProxy::new(&conn)?;
    let mut players = Vec::new();
    for name in dbus.list_names()? {
        let name = name.to_string();
        if name.starts_with(MPRIS_PREFIX) {
            if let Some(p) = fetch_player(&conn, &dbus, &name) {
                players.push(p);
            }
        }
    }
    players.sort_by(|a, b| a.bus_name.cmp(&b.bus_name));
    Ok(players)
}

fn run(conn: Connection, tx: Sender<Vec<Player>>) -> zbus::Result<()> {
    let dbus = DBusProxy::new(&conn)?;

    // Subscribe BEFORE enumerating so a player (dis)appearing mid-setup is not
    // missed. One iterator sees both rules; non-signal traffic is filtered out.
    dbus.add_match_rule(
        MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.freedesktop.DBus")?
            .member("NameOwnerChanged")?
            .arg0ns("org.mpris.MediaPlayer2")?
            .build(),
    )?;
    dbus.add_match_rule(
        MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(PROPS_IFACE)?
            .member("PropertiesChanged")?
            .path(MPRIS_PATH)?
            .build(),
    )?;
    let messages = MessageIterator::from(&conn);

    // bus name -> player (BTreeMap: stable snapshot order for JSON dedupe);
    // unique owner name -> bus name (PropertiesChanged arrives from the owner).
    let mut players: BTreeMap<String, Player> = BTreeMap::new();
    let mut owners: HashMap<String, String> = HashMap::new();

    for name in dbus.list_names()? {
        let name = name.to_string();
        if !name.starts_with(MPRIS_PREFIX) {
            continue;
        }
        if let Ok(owner) = dbus.get_name_owner(BusName::try_from(name.as_str())?) {
            owners.insert(owner.to_string(), name.clone());
        }
        if let Some(p) = fetch_player(&conn, &dbus, &name) {
            players.insert(name, p);
        }
    }
    send_snapshot(&tx, &players)?;

    for msg in messages {
        let Ok(msg) = msg else { continue };
        let header = msg.header();
        if header.primary().msg_type() != zbus::message::Type::Signal {
            continue;
        }
        let member = header.member().map(|m| m.as_str().to_owned());
        match member.as_deref() {
            Some("NameOwnerChanged") => {
                let Ok((name, old, new)) = msg.body().deserialize::<(String, String, String)>()
                else {
                    continue;
                };
                if !name.starts_with(MPRIS_PREFIX) {
                    continue;
                }
                owners.remove(&old);
                if new.is_empty() {
                    if players.remove(&name).is_none() {
                        continue;
                    }
                } else {
                    owners.insert(new, name.clone());
                    match fetch_player(&conn, &dbus, &name) {
                        Some(p) => {
                            players.insert(name, p);
                        }
                        None => continue,
                    }
                }
                send_snapshot(&tx, &players)?;
            }
            Some("PropertiesChanged") => {
                let Some(name) = header
                    .sender()
                    .and_then(|s| owners.get(s.as_str()))
                    .cloned()
                else {
                    continue;
                };
                let Ok((_iface, changed, invalidated)) = msg
                    .body()
                    .deserialize::<(String, HashMap<String, OwnedValue>, Vec<String>)>()
                else {
                    continue;
                };
                let Some(player) = players.get_mut(&name) else {
                    // player claimed its name before its properties object was
                    // up (initial GetAll failed); recover on its first signal
                    if let Some(fresh) = fetch_player(&conn, &dbus, &name) {
                        players.insert(name, fresh);
                        send_snapshot(&tx, &players)?;
                    }
                    continue;
                };
                let before = player.clone();
                if invalidated.is_empty() {
                    apply_props(player, &changed);
                } else if let Some(fresh) = fetch_player(&conn, &dbus, &name) {
                    // rare; re-read everything rather than track which key
                    // belongs to which interface
                    *player = fresh;
                }
                if *player != before {
                    send_snapshot(&tx, &players)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn send_snapshot(tx: &Sender<Vec<Player>>, players: &BTreeMap<String, Player>) -> zbus::Result<()> {
    tx.send_blocking(players.values().cloned().collect())
        .map_err(|_| zbus::Error::Failure("dock shutting down".into()))
}

/// Read every cached field of one player. None = the player vanished or
/// answers garbage; it simply gets no menu section.
fn fetch_player(conn: &Connection, dbus: &DBusProxy, name: &str) -> Option<Player> {
    let props = Proxy::new(conn, name, MPRIS_PATH, PROPS_IFACE).ok()?;
    let root: HashMap<String, OwnedValue> = props.call("GetAll", &(ROOT_IFACE,)).ok()?;
    let play: HashMap<String, OwnedValue> = props.call("GetAll", &(PLAYER_IFACE,)).ok()?;
    let pid = BusName::try_from(name)
        .ok()
        .and_then(|b| dbus.get_connection_unix_process_id(b).ok());
    let mut player = Player {
        bus_name: name.to_string(),
        identity: String::new(),
        desktop_entry: String::new(),
        pid,
        status: "Stopped".to_string(),
        // Conservative defaults: a broken/incomplete player should not expose
        // menu actions that are likely to fail. Compliant players report these.
        can_control: false,
        can_play: false,
        can_pause: false,
        can_stop: false,
        can_go_previous: false,
        can_go_next: false,
        can_quit: false,
        can_raise: false,
    };
    apply_props(&mut player, &root);
    apply_props(&mut player, &play);
    Some(player)
}

/// Fold a property map (GetAll result or PropertiesChanged delta) into the cache.
fn apply_props(p: &mut Player, m: &HashMap<String, OwnedValue>) {
    let get_str = |k: &str| -> Option<String> { m.get(k).and_then(|v| String::try_from(v.clone()).ok()) };
    let get_bool = |k: &str| -> Option<bool> { m.get(k).and_then(|v| bool::try_from(v.clone()).ok()) };
    if let Some(v) = get_str("Identity") {
        p.identity = v;
    }
    if let Some(v) = get_str("DesktopEntry") {
        p.desktop_entry = v;
    }
    if let Some(v) = get_str("PlaybackStatus") {
        p.status = v;
    }
    if let Some(v) = get_bool("CanControl") {
        p.can_control = v;
    }
    if let Some(v) = get_bool("CanPlay") {
        p.can_play = v;
    }
    if let Some(v) = get_bool("CanPause") {
        p.can_pause = v;
    }
    if let Some(v) = get_bool("CanStop") {
        p.can_stop = v;
    }
    if let Some(v) = get_bool("CanGoPrevious") {
        p.can_go_previous = v;
    }
    if let Some(v) = get_bool("CanGoNext") {
        p.can_go_next = v;
    }
    if let Some(v) = get_bool("CanQuit") {
        p.can_quit = v;
    }
    if let Some(v) = get_bool("CanRaise") {
        p.can_raise = v;
    }
}
