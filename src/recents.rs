//! Lazy KActivities Recent Files provider (context-menu slice 5).
//!
//! Requests arrive only when an eligible app menu opens. A single worker keeps
//! D-Bus and SQLite off the GTK thread, checks KDE's activity/privacy state, and
//! caches by the database/WAL fingerprint. Missing KDE services, config, schema,
//! or database are all ordinary "no recents" outcomes.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use async_channel::{Receiver, Sender};
use gtk4::gio;
use gtk4::gio::prelude::*;
use gtk4::glib;
use rusqlite::{Connection as SqliteConnection, OpenFlags};
use zbus::blocking::{connection::Builder as ConnectionBuilder, Connection, Proxy};

const ACTIVITY_SERVICE: &str = "org.kde.ActivityManager";
const ACTIVITY_PATH: &str = "/ActivityManager/Activities";
const ACTIVITY_IFACE: &str = "org.kde.ActivityManager.Activities";
const KAMD_CONFIG_GROUP: &str = "Plugin-org.kde.ActivityManager.Resources.Scoring";
const DBUS_TIMEOUT: Duration = Duration::from_millis(75);
const SQLITE_BUSY_TIMEOUT: Duration = Duration::from_millis(25);
const CANDIDATE_LIMIT: usize = 100;
const CACHE_LIMIT: usize = 64;

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct RecentDto {
    pub uri: String,
    pub label: String,
    pub icon: String,
    /// Present only when another item has the same label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Request {
    pub request_id: String,
    pub app_id: String,
    pub limit: u8,
}

#[derive(Clone, Debug)]
pub struct Response {
    pub request_id: String,
    pub app_id: String,
    pub items: Vec<RecentDto>,
}

fn collapse_queued_requests(
    mut request: Request,
    requests: &Receiver<Request>,
    responses: &Sender<Response>,
) -> Option<Request> {
    while let Ok(newer) = requests.try_recv() {
        responses
            .send_blocking(Response {
                request_id: request.request_id,
                app_id: request.app_id,
                items: Vec::new(),
            })
            .ok()?;
        request = newer;
    }
    Some(request)
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct CacheKey {
    app_id: String,
    activity: String,
    limit: u8,
}

#[derive(Clone)]
struct CacheEntry {
    fingerprint: Fingerprint,
    items: Vec<RecentDto>,
    last_used: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Fingerprint {
    database: FileStamp,
    wal: FileStamp,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct FileStamp {
    len: u64,
    modified_ns: u128,
}

pub fn spawn(requests: Receiver<Request>, responses: Sender<Response>) {
    std::thread::spawn(move || {
        let mut worker = Worker::default();
        while let Ok(request) = requests.recv_blocking() {
            // Only the latest unopened menu needs provider work. Explicitly
            // resolve superseded requests before replacing them, so collapsing
            // remains correct even if a future caller does not cancel first.
            let Some(request) = collapse_queued_requests(request, &requests, &responses) else {
                return;
            };
            let items = worker.query(&request.app_id, request.limit);
            if responses
                .send_blocking(Response {
                    request_id: request.request_id,
                    app_id: request.app_id,
                    items,
                })
                .is_err()
            {
                return;
            }
        }
    });
}

#[derive(Default)]
struct Worker {
    bus: Option<Connection>,
    cache: HashMap<CacheKey, CacheEntry>,
    cache_clock: u64,
}

impl Worker {
    fn next_cache_stamp(&mut self) -> u64 {
        self.cache_clock = self.cache_clock.saturating_add(1);
        self.cache_clock
    }

    fn cached(&mut self, key: &CacheKey, fingerprint: Fingerprint) -> Option<Vec<RecentDto>> {
        let stamp = self.next_cache_stamp();
        let entry = self.cache.get_mut(key)?;
        if entry.fingerprint != fingerprint {
            return None;
        }
        entry.last_used = stamp;
        Some(entry.items.clone())
    }

    fn store_cached(&mut self, key: CacheKey, fingerprint: Fingerprint, items: Vec<RecentDto>) {
        if self.cache.len() >= CACHE_LIMIT && !self.cache.contains_key(&key) {
            if let Some(oldest) = self
                .cache
                .iter()
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(key, _)| key.clone())
            {
                self.cache.remove(&oldest);
            }
        }
        let last_used = self.next_cache_stamp();
        self.cache.insert(
            key,
            CacheEntry {
                fingerprint,
                items,
                last_used,
            },
        );
    }

    fn query(&mut self, app_id: &str, limit: u8) -> Vec<RecentDto> {
        if app_id.is_empty() || !supports_app(app_id) || !kde_history_allowed() {
            return Vec::new();
        }
        let db_path = database_path();
        let Some(fingerprint) = database_fingerprint(&db_path) else {
            return Vec::new();
        };
        if self.bus.is_none() {
            self.bus = connect_activity_bus();
        }
        let Some(activity) = self.bus.as_ref().and_then(current_activity) else {
            return Vec::new();
        };
        let limit = limit.clamp(1, crate::config::RECENT_FILES_LIMIT_MAX);
        let key = CacheKey {
            app_id: app_id.to_string(),
            activity: activity.clone(),
            limit,
        };
        if let Some(items) = self.cached(&key, fingerprint) {
            return items;
        }
        let Ok(items) = query_database(&db_path, &activity, app_id, limit) else {
            // A live WAL can be briefly busy and schemas can be repaired or
            // upgraded in place. Do not turn a transient failure into a sticky
            // cached empty result; the next menu open gets another attempt.
            return Vec::new();
        };
        self.store_cached(key, fingerprint, items.clone());
        items
    }
}

/// System Settings' useful KCM shortcuts come from desktop Actions. Its
/// KActivities document agents contain unrelated helper/import files.
pub fn supports_app(app_id: &str) -> bool {
    !matches!(app_id, "systemsettings" | "org.kde.systemsettings")
}

fn connect_activity_bus() -> Option<Connection> {
    ConnectionBuilder::session()
        .ok()?
        .method_timeout(DBUS_TIMEOUT)
        .build()
        .ok()
}

fn current_activity(conn: &Connection) -> Option<String> {
    let proxy = Proxy::new(conn, ACTIVITY_SERVICE, ACTIVITY_PATH, ACTIVITY_IFACE).ok()?;
    proxy
        .call::<_, _, String>("CurrentActivity", &())
        .ok()
        .filter(|id| !id.is_empty())
}

fn kde_history_allowed() -> bool {
    kde_history_allowed_at(&kde_history_config_path())
}

fn kde_history_allowed_at(path: &Path) -> bool {
    if !path.is_file() {
        return true;
    }
    let key_file = glib::KeyFile::new();
    if key_file
        .load_from_file(path, glib::KeyFileFlags::NONE)
        .is_err()
    {
        return false;
    }
    match key_file.integer(KAMD_CONFIG_GROUP, "what-to-remember") {
        Ok(mode) => mode != 2,
        Err(error)
            if error.matches(glib::KeyFileError::GroupNotFound)
                || error.matches(glib::KeyFileError::KeyNotFound) =>
        {
            true
        }
        Err(_) => false,
    }
}

fn kde_history_config_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let config = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    PathBuf::from(config).join("kactivitymanagerd-pluginsrc")
}

pub fn database_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let data = std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share"));
    PathBuf::from(data)
        .join("kactivitymanagerd")
        .join("resources")
        .join("database")
}

fn database_fingerprint(path: &Path) -> Option<Fingerprint> {
    if !path.is_file() {
        return None;
    }
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    Some(Fingerprint {
        database: file_stamp(path),
        wal: file_stamp(&wal),
    })
}

fn file_stamp(path: &Path) -> FileStamp {
    let Ok(meta) = std::fs::metadata(path) else {
        return FileStamp::default();
    };
    let modified_ns = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    FileStamp {
        len: meta.len(),
        modified_ns,
    }
}

fn query_database(
    path: &Path,
    activity: &str,
    app_id: &str,
    limit: u8,
) -> rusqlite::Result<Vec<RecentDto>> {
    let conn = SqliteConnection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(SQLITE_BUSY_TIMEOUT)?;
    conn.pragma_update(None, "query_only", true)?;

    let mut out = Vec::with_capacity(limit as usize);
    let mut seen = HashSet::new();
    append_agent_results(&conn, activity, app_id, limit as usize, &mut seen, &mut out)?;

    // KActivities agents are inconsistent in the wild. Preserve exact-ID
    // results first, then use the final dotted component only to fill gaps.
    if out.len() < limit as usize {
        if let Some(alias) = app_id.rsplit('.').next().filter(|part| *part != app_id) {
            append_agent_results(&conn, activity, alias, limit as usize, &mut seen, &mut out)?;
        }
    }
    out.truncate(limit as usize);
    add_duplicate_details(&mut out);
    Ok(out)
}

fn append_agent_results(
    conn: &SqliteConnection,
    activity: &str,
    agent: &str,
    limit: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<RecentDto>,
) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare(
        "SELECT rsc.targettedResource, COALESCE(ri.mimetype, '')
         FROM ResourceScoreCache rsc
         LEFT JOIN ResourceInfo ri ON ri.targettedResource = rsc.targettedResource
         WHERE rsc.usedActivity = ?1 AND rsc.initiatingAgent = ?2
         ORDER BY rsc.lastUpdate DESC LIMIT ?3",
    )?;
    let rows = stmt.query_map(
        rusqlite::params![activity, agent, CANDIDATE_LIMIT as i64],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
    )?;
    for row in rows {
        let (resource, mimetype) = row?;
        let Some(item) = normalize_resource(&resource, &mimetype) else {
            continue;
        };
        if seen.insert(item.uri.clone()) {
            out.push(item);
            if out.len() >= limit {
                break;
            }
        }
    }
    Ok(())
}

fn normalize_resource(raw: &str, db_mimetype: &str) -> Option<RecentDto> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let (file, local_path) = if Path::new(raw).is_absolute() {
        let path = PathBuf::from(raw);
        (gio::File::for_path(&path), Some(path))
    } else {
        let scheme_end = raw.find(':')?;
        let scheme = &raw[..scheme_end];
        let mut chars = scheme.chars();
        if !chars.next().is_some_and(|c| c.is_ascii_alphabetic())
            || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            return None;
        }
        let file = gio::File::for_uri(raw);
        let path = file.path();
        (file, path)
    };

    if local_path.as_ref().is_some_and(|path| !path.exists()) {
        return None;
    }
    let is_folder =
        local_path.as_ref().is_some_and(|path| path.is_dir()) || db_mimetype == "inode/directory";
    let basename = file
        .basename()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty());
    let scheme = file.uri_scheme().map(|s| s.to_string()).unwrap_or_default();
    let uri = file.uri().to_string();
    let without_suffix = uri.split(['?', '#']).next().unwrap_or(&uri);
    let remote_root = scheme != "file" && without_suffix.ends_with('/');
    let label = if remote_root {
        uri.clone()
    } else {
        basename.unwrap_or_else(|| file.parse_name().to_string())
    };
    let mimetype = if is_folder {
        "inode/directory".to_string()
    } else if !db_mimetype.is_empty() {
        db_mimetype.to_string()
    } else {
        let basename_path = file.basename();
        let guess_path = local_path.as_deref().or(basename_path.as_deref());
        gio::content_type_guess(guess_path, &[]).0.to_string()
    };
    let icon = themed_content_icon(&mimetype);
    Some(RecentDto {
        uri,
        label,
        icon,
        detail: None,
    })
}

/// First MIME-specific name from GIO's ordered themed-icon candidates.
fn themed_content_icon(mimetype: &str) -> String {
    let icon = gio::content_type_get_icon(mimetype);
    icon.downcast_ref::<gio::ThemedIcon>()
        .and_then(|themed| themed.names().first().map(|name| name.to_string()))
        .or_else(|| gio::content_type_get_generic_icon_name(mimetype).map(|name| name.to_string()))
        .unwrap_or_else(|| "text-x-generic".to_string())
}

fn add_duplicate_details(items: &mut [RecentDto]) {
    let mut counts = HashMap::new();
    for item in items.iter() {
        *counts.entry(item.label.clone()).or_insert(0usize) += 1;
    }
    for item in items {
        if counts.get(&item.label).copied().unwrap_or_default() > 1 {
            item.detail = Some(display_location(&item.uri));
        }
    }
}

fn display_location(uri: &str) -> String {
    let file = gio::File::for_uri(uri);
    let Some(path) = file.path() else {
        // Query/fragment data is irrelevant for disambiguation and can contain
        // long OAuth state or tokens. Keep it in the launch URI, never the menu.
        let bare = uri.split(['?', '#']).next().unwrap_or(uri);
        // The scheme itself rarely distinguishes browser items; dropping it
        // buys room for the host and final path components that do.
        return bare
            .split_once("://")
            .map(|(_, rest)| rest)
            .unwrap_or(bare)
            .to_string();
    };
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if let Some(home) = home.as_deref() {
        if let Ok(relative) = path.strip_prefix(home) {
            return if relative.as_os_str().is_empty() {
                "~".to_string()
            } else {
                format!("~/{}", relative.to_string_lossy())
            };
        }
    }
    path.to_string_lossy().into_owned()
}

pub fn check(app_ids: &[String], limit: u8) -> Result<Vec<(String, Vec<RecentDto>)>, String> {
    if !kde_history_allowed() {
        return Err("KActivities history is disabled by KDE privacy settings".into());
    }
    let conn = connect_activity_bus().ok_or("KActivities session service is unavailable")?;
    let activity = current_activity(&conn).ok_or("cannot resolve current KDE activity")?;
    let path = database_path();
    if database_fingerprint(&path).is_none() {
        return Err(format!("KActivities database is unavailable at {:?}", path));
    }
    let mut out = Vec::new();
    for app_id in app_ids {
        let items = if supports_app(app_id) {
            query_database(&path, &activity, app_id, limit)
                .map_err(|e| format!("query {app_id}: {e}"))?
        } else {
            Vec::new()
        };
        out.push((app_id.clone(), items));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DB: AtomicU64 = AtomicU64::new(1);

    fn fixture() -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "svelte-dock-recents-{}-{}",
            std::process::id(),
            NEXT_DB.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&base).unwrap();
        let db = base.join("database");
        let conn = SqliteConnection::open(&db).unwrap();
        conn.execute_batch(
            "CREATE TABLE ResourceScoreCache (\
               usedActivity TEXT, initiatingAgent TEXT, targettedResource TEXT,\
               scoreType INTEGER, cachedScore FLOAT, firstUpdate INTEGER, lastUpdate INTEGER,\
               PRIMARY KEY(usedActivity, initiatingAgent, targettedResource));\
             CREATE TABLE ResourceInfo (\
               targettedResource TEXT PRIMARY KEY, title TEXT, mimetype TEXT,\
               autoTitle INTEGER, autoMimetype INTEGER);",
        )
        .unwrap();
        drop(conn);
        (db, base)
    }

    fn insert(db: &Path, agent: &str, resource: &str, last: i64, mime: &str) {
        let conn = SqliteConnection::open(db).unwrap();
        conn.execute(
            "INSERT INTO ResourceScoreCache VALUES ('activity', ?1, ?2, 0, 0, ?3, ?3)",
            rusqlite::params![agent, resource, last],
        )
        .unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO ResourceInfo VALUES (?1, '', ?2, 0, 0)",
            rusqlite::params![resource, mime],
        )
        .unwrap();
    }

    fn cache_key(app_id: &str) -> CacheKey {
        CacheKey {
            app_id: app_id.to_string(),
            activity: "activity".into(),
            limit: 10,
        }
    }

    fn cache_item(label: &str) -> RecentDto {
        RecentDto {
            uri: format!("file:///{label}"),
            label: label.into(),
            icon: "text-plain".into(),
            detail: None,
        }
    }

    fn fingerprint() -> Fingerprint {
        Fingerprint {
            database: FileStamp {
                len: 1,
                modified_ns: 1,
            },
            wal: FileStamp::default(),
        }
    }

    #[test]
    fn queued_request_collapse_explicitly_resolves_every_superseded_request() {
        let (request_tx, request_rx) = async_channel::unbounded();
        let (response_tx, response_rx) = async_channel::unbounded();
        for id in ["second", "third"] {
            request_tx
                .send_blocking(Request {
                    request_id: id.into(),
                    app_id: format!("org.example.{id}"),
                    limit: 10,
                })
                .unwrap();
        }
        let newest = collapse_queued_requests(
            Request {
                request_id: "first".into(),
                app_id: "org.example.first".into(),
                limit: 10,
            },
            &request_rx,
            &response_tx,
        )
        .unwrap();

        assert_eq!(newest.request_id, "third");
        for expected in ["first", "second"] {
            let response = response_rx.recv_blocking().unwrap();
            assert_eq!(response.request_id, expected);
            assert!(response.items.is_empty());
        }
        assert!(response_rx.try_recv().is_err());
    }

    #[test]
    fn cache_evicts_only_the_least_recently_used_entry() {
        let mut worker = Worker::default();
        let fingerprint = fingerprint();
        for i in 0..CACHE_LIMIT {
            worker.store_cached(
                cache_key(&format!("App{i}")),
                fingerprint,
                vec![cache_item(&format!("item{i}"))],
            );
        }
        let first = cache_key("App0");
        assert!(worker.cached(&first, fingerprint).is_some());

        worker.store_cached(cache_key("App64"), fingerprint, vec![cache_item("item64")]);

        assert_eq!(worker.cache.len(), CACHE_LIMIT);
        assert!(worker.cache.contains_key(&first));
        assert!(!worker.cache.contains_key(&cache_key("App1")));
        assert!(worker.cache.contains_key(&cache_key("App64")));
    }

    #[test]
    fn exact_results_stay_ahead_of_alias_fill_and_dedupe() {
        let (db, base) = fixture();
        let exact = base.join("exact.txt");
        let shared = base.join("shared.txt");
        let alias = base.join("alias.txt");
        for path in [&exact, &shared, &alias] {
            std::fs::write(path, "x").unwrap();
        }
        insert(
            &db,
            "org.example.App",
            exact.to_str().unwrap(),
            10,
            "text/plain",
        );
        insert(
            &db,
            "org.example.App",
            shared.to_str().unwrap(),
            9,
            "text/plain",
        );
        insert(&db, "App", alias.to_str().unwrap(), 99, "text/plain");
        insert(&db, "App", shared.to_str().unwrap(), 98, "text/plain");

        let items = query_database(&db, "activity", "org.example.App", 3).unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].label, "exact.txt");
        assert_eq!(items[1].label, "shared.txt");
        assert_eq!(items[2].label, "alias.txt");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn missing_files_are_skipped_and_limit_ten_is_enforced() {
        let (db, base) = fixture();
        insert(
            &db,
            "org.example.App",
            "/definitely/missing",
            999,
            "text/plain",
        );
        for i in 0..12 {
            let path = base.join(format!("{i}.txt"));
            std::fs::write(&path, "x").unwrap();
            insert(
                &db,
                "org.example.App",
                path.to_str().unwrap(),
                i,
                "text/plain",
            );
        }
        let items = query_database(&db, "activity", "org.example.App", 10).unwrap();
        assert_eq!(items.len(), 10);
        assert_eq!(items[0].label, "11.txt");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn paths_become_file_uris_and_invalid_resources_are_ignored() {
        let (db, base) = fixture();
        let path = base.join("with space.txt");
        std::fs::write(&path, "x").unwrap();
        insert(&db, "App", path.to_str().unwrap(), 3, "text/plain");
        insert(&db, "App", "not a uri", 2, "text/plain");
        let items = query_database(&db, "activity", "App", 10).unwrap();
        assert_eq!(items.len(), 1);
        assert!(items[0].uri.starts_with("file://"));
        assert!(items[0].uri.contains("with%20space.txt"));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn remote_roots_are_filename_less_connections() {
        let item = normalize_resource("trash:/", "inode/directory").unwrap();
        assert_eq!(item.label, "trash:/");
    }

    #[test]
    fn mime_specific_icon_precedes_generic_fallbacks() {
        assert_eq!(themed_content_icon("text/markdown"), "text-markdown");
    }

    #[test]
    fn duplicate_labels_get_home_abbreviated_location_details() {
        let home = std::env::var("HOME").unwrap();
        let mut items = vec![
            RecentDto {
                uri: gio::File::for_path(format!("{home}/Downloads"))
                    .uri()
                    .to_string(),
                label: "Downloads".into(),
                icon: "folder".into(),
                detail: None,
            },
            RecentDto {
                uri: "file:///media/data/Downloads".into(),
                label: "Downloads".into(),
                icon: "folder".into(),
                detail: None,
            },
            RecentDto {
                uri: "file:///tmp/Other".into(),
                label: "Other".into(),
                icon: "folder".into(),
                detail: None,
            },
        ];
        add_duplicate_details(&mut items);
        assert_eq!(items[0].detail.as_deref(), Some("~/Downloads"));
        assert_eq!(items[1].detail.as_deref(), Some("/media/data/Downloads"));
        assert_eq!(items[2].detail, None);
    }

    #[test]
    fn generic_recents_are_suppressed_for_system_settings_only() {
        assert!(!supports_app("systemsettings"));
        assert!(!supports_app("org.kde.systemsettings"));
        assert!(supports_app("org.kde.dolphin"));
    }

    #[test]
    fn kde_no_applications_privacy_mode_is_a_hard_gate() {
        let dir = std::env::temp_dir().join(format!(
            "svelte-dock-kamd-config-{}-{}",
            std::process::id(),
            NEXT_DB.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("kactivitymanagerd-pluginsrc");
        std::fs::write(
            &path,
            "[Plugin-org.kde.ActivityManager.Resources.Scoring]\nwhat-to-remember=2\n",
        )
        .unwrap();
        assert!(!kde_history_allowed_at(&path));
        std::fs::write(
            &path,
            "[Plugin-org.kde.ActivityManager.Resources.Scoring]\nwhat-to-remember=0\n",
        )
        .unwrap();
        assert!(kde_history_allowed_at(&path));
        std::fs::write(&path, "[Unrelated]\nenabled=true\n").unwrap();
        assert!(kde_history_allowed_at(&path));
        std::fs::write(&path, "not a valid key file").unwrap();
        assert!(!kde_history_allowed_at(&path));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_or_wrong_schema_is_an_empty_error_not_a_panic() {
        let missing = std::env::temp_dir().join("svelte-dock-no-such-recents-db");
        assert!(query_database(&missing, "activity", "App", 10).is_err());
        let (db, base) = fixture();
        SqliteConnection::open(&db)
            .unwrap()
            .execute("DROP TABLE ResourceScoreCache", [])
            .unwrap();
        assert!(query_database(&db, "activity", "App", 10).is_err());
        let _ = std::fs::remove_dir_all(base);
    }
}
