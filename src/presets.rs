//! The preset store: a directory of files in the export format, where the
//! directory IS the list.
//!
//! Presets used to live inline in `config.json`, which made them ~90% of a file
//! rewritten on every slider commit and ~80% of the snapshot pushed to the
//! Settings page on every preview tick. They are now one file each under
//! `~/.config/surfboard/presets/`, in exactly the format
//! [`crate::preset_file`] exports — so a stored preset and an exported one are
//! the same thing, "export" is a re-encode and "import" is a write.
//!
//! **No index anywhere.** A list in `config.json` would be a second source of
//! truth: saving a preset would be two writes (file, then config) with a window
//! where a crash leaves a dangling reference, and any file added or removed
//! behind our back would need reconciling. Scanning the directory has neither
//! problem, makes dropping a file in a working install, and costs one readdir.
//!
//! The scan is lazy: the dock never asks for a preset — only the Settings
//! window does (baselines, the list, load/save) — so a session that never opens
//! Settings does no preset I/O at all.

use std::path::{Path, PathBuf};

use crate::config::{normalized_preset_name, DockSettings, PRESET_NAME_MAX};
use crate::preset_file;

const DIR_NAME: &str = "presets";
/// Double extension: still obviously JSON to an editor, still obviously ours in
/// a folder. Matches what export suggests.
const SUFFIX: &str = ".surfboard.json";

/// One preset on disk. The name is the one inside the file, not the file name:
/// preset names allow characters (and case collisions) a file name cannot carry.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    /// When the file was last written, as epoch milliseconds — what the
    /// Settings list shows as "Saved yesterday". `None` if the filesystem
    /// won't say.
    pub saved_ms: Option<i64>,
    /// The app version recorded in the file. Empty when it carries none.
    pub app_version: String,
}

/// Why a write could not happen. `Display` is the exact user-facing sentence —
/// these reach the dialog's error line and the Presets section's result line.
#[derive(Debug, PartialEq)]
pub enum StoreError {
    InvalidName,
    NameTaken(String),
    Io(String),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::InvalidName => f.write_str("Enter a name for the preset."),
            StoreError::NameTaken(name) => {
                write!(f, "A preset named \u{201c}{name}\u{201d} already exists.")
            }
            StoreError::Io(error) => write!(f, "Could not write the preset: {error}"),
        }
    }
}

#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    entries: Vec<Entry>,
    /// The directory has been read at least once this session.
    scanned: bool,
}

impl Store {
    /// The real store, under the config directory. Not scanned yet.
    pub fn open() -> Self {
        Self::with_dir(dir())
    }

    pub fn with_dir(dir: PathBuf) -> Self {
        Self {
            dir,
            entries: Vec::new(),
            scanned: false,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Re-read the directory. Called on Settings window open and from the
    /// section's own refresh, so a preset dropped in (or deleted) outside the
    /// app shows up without a restart.
    pub fn rescan(&mut self) {
        self.scanned = true;
        self.entries.clear();
        let listing = match std::fs::read_dir(&self.dir) {
            Ok(listing) => listing,
            Err(error) => {
                // A store nobody has saved into yet is empty, not broken.
                if error.kind() != std::io::ErrorKind::NotFound {
                    eprintln!("[presets] cannot read {}: {error}", self.dir.display());
                }
                return;
            }
        };
        let mut found: Vec<Entry> = Vec::new();
        for item in listing.flatten() {
            let path = item.path();
            if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(imported) = preset_file::decode(&raw) else {
                // Someone else's JSON sharing the folder. Not an error worth
                // shouting about on every scan.
                continue;
            };
            let name = normalized_preset_name(&imported.name)
                .or_else(|| normalized_preset_name(&stem_name(&path)))
                .unwrap_or_else(|| "Preset".into());
            let saved_ms = std::fs::metadata(&path)
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|since| since.as_millis() as i64);
            found.push(Entry {
                name,
                path,
                saved_ms,
                app_version: imported.app_version,
            });
        }
        // Two files can claim one name (a hand-copied file, or names that only
        // differ by case). First by file name wins, deterministically.
        found.sort_by(|a, b| a.path.cmp(&b.path));
        let mut seen = std::collections::HashSet::new();
        found.retain(|entry| seen.insert(entry.name.to_lowercase()));
        found.sort_by_key(|entry| entry.name.to_lowercase());
        self.entries = found;
    }

    fn ensure(&mut self) {
        if !self.scanned {
            self.rescan();
        }
    }

    pub fn entries(&mut self) -> &[Entry] {
        self.ensure();
        &self.entries
    }

    #[cfg(test)]
    fn names(&mut self) -> Vec<String> {
        self.entries().iter().map(|e| e.name.clone()).collect()
    }

    /// Read one preset. Deliberately not cached: the file is the truth, and
    /// this runs when a human clicks something, never in a frame path.
    pub fn settings(&mut self, name: &str) -> Option<DockSettings> {
        let path = self.entries().iter().find(|e| e.name == name)?.path.clone();
        let raw = std::fs::read_to_string(&path).ok()?;
        preset_file::decode(&raw).ok().map(|p| p.settings)
    }

    /// Exact-name membership, matching what `remove` and `settings` accept.
    pub fn contains(&mut self, name: &str) -> bool {
        self.entries().iter().any(|e| e.name == name)
    }

    /// Case-insensitive: "night" and "Night" are one slot, as they were when
    /// presets lived in a list.
    pub fn taken(&mut self, name: &str) -> bool {
        self.entries()
            .iter()
            .any(|e| e.name.eq_ignore_ascii_case(name))
    }

    /// The name an import should arrive prefilled with: `wanted` if free, else
    /// the first free "Name (2)", "Name (3)", … The bound is preserved by
    /// trimming the base, never the suffix — a truncated name is still
    /// recognisable, a truncated "(2)" would collide again.
    pub fn unique_name(&mut self, wanted: &str) -> String {
        let base = normalized_preset_name(wanted).unwrap_or_else(|| "Imported preset".into());
        if !self.taken(&base) {
            return base;
        }
        for n in 2..1000 {
            let suffix = format!(" ({n})");
            let room = PRESET_NAME_MAX.saturating_sub(suffix.chars().count());
            let stem: String = base.chars().take(room).collect();
            let candidate = format!("{}{suffix}", stem.trim_end());
            if !self.taken(&candidate) {
                return candidate;
            }
        }
        base
    }

    /// Save under `raw_name`, replacing a preset of that name (case-insensitive,
    /// like the Settings entry always has) in the file it already occupies.
    pub fn save(&mut self, raw_name: &str, settings: &DockSettings) -> Result<String, StoreError> {
        let name = normalized_preset_name(raw_name).ok_or(StoreError::InvalidName)?;
        let existing = self
            .entries()
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(&name))
            .cloned();
        // Keep the name the user already knows: saving over "Night" as "night"
        // updates Night, exactly as the inline list did.
        let (name, path) = match existing {
            Some(entry) => (entry.name, entry.path),
            None => {
                let path = self.dir.join(self.free_file_name(&name));
                (name, path)
            }
        };
        self.write(&path, &name, settings)?;
        self.rescan();
        Ok(name)
    }

    /// Add a preset that must not exist yet (import). A taken name is refused
    /// rather than overwritten: `save`'s replace-in-place is a choice the user
    /// makes by typing a name they know, an import is not.
    pub fn add(&mut self, raw_name: &str, settings: &DockSettings) -> Result<String, StoreError> {
        let name = normalized_preset_name(raw_name).ok_or(StoreError::InvalidName)?;
        if self.taken(&name) {
            return Err(StoreError::NameTaken(name));
        }
        let path = self.dir.join(self.free_file_name(&name));
        self.write(&path, &name, settings)?;
        self.rescan();
        Ok(name)
    }

    pub fn remove(&mut self, name: &str) -> Result<bool, StoreError> {
        let Some(path) = self
            .entries()
            .iter()
            .find(|e| e.name == name)
            .map(|e| e.path.clone())
        else {
            return Ok(false);
        };
        std::fs::remove_file(&path).map_err(|error| StoreError::Io(error.to_string()))?;
        self.rescan();
        Ok(true)
    }

    fn write(
        &self,
        path: &Path,
        name: &str,
        settings: &DockSettings,
    ) -> Result<(), StoreError> {
        std::fs::create_dir_all(&self.dir).map_err(|e| StoreError::Io(e.to_string()))?;
        let text = preset_file::encode(name, settings);
        // Same-directory rename, like config::save: a crash cannot leave half a
        // preset behind for the next scan to read.
        let temporary = path.with_extension("tmp");
        std::fs::write(&temporary, text).map_err(|e| StoreError::Io(e.to_string()))?;
        std::fs::rename(&temporary, path).map_err(|e| StoreError::Io(e.to_string()))
    }

    /// A file name for `name` that no current entry occupies. Compared
    /// case-insensitively because the file system may fold case even where the
    /// preset names do not collide.
    fn free_file_name(&self, name: &str) -> String {
        let base = slug(name);
        let taken = |candidate: &str| {
            self.entries.iter().any(|entry| {
                entry
                    .path
                    .file_name()
                    .and_then(|f| f.to_str())
                    .is_some_and(|existing| existing.eq_ignore_ascii_case(candidate))
            })
        };
        let first = format!("{base}{SUFFIX}");
        if !taken(&first) {
            return first;
        }
        for n in 2..1000 {
            let candidate = format!("{base}-{n}{SUFFIX}");
            if !taken(&candidate) {
                return candidate;
            }
        }
        first
    }
}

/// `~/.config/surfboard/presets`.
fn dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let cfg = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    PathBuf::from(cfg).join("surfboard").join(DIR_NAME)
}

/// File name minus both halves of the double extension.
fn stem_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    stem.strip_suffix(".surfboard").unwrap_or(stem).to_string()
}

/// Preset name -> file name stem. Lossy on purpose: the authoritative name
/// lives inside the file, so this only has to be readable and safe. Distinct
/// names that slug the same are separated by `free_file_name`'s suffix.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_alphanumeric() || matches!(ch, ' ' | '-' | '_' | '(' | ')') {
            out.push(ch);
        } else {
            out.push('-');
        }
    }
    let out = out.trim().trim_matches('.').trim();
    if out.is_empty() {
        "preset".into()
    } else {
        out.chars().take(PRESET_NAME_MAX).collect()
    }
}

/// The settings the changed-value dots measure against: the active preset's,
/// or factory defaults when there is no active preset — or when its file is
/// gone, which is the same answer and needs no pruning anywhere.
pub fn baseline_settings(config: &crate::config::Config, store: &mut Store) -> DockSettings {
    config
        .active_preset
        .as_deref()
        .and_then(|name| store.settings(name))
        .unwrap_or_default()
}

/// One-time move of presets that still live inline in `config.json` (every
/// install before 2026-08-21). Each becomes a file; the inline list is only
/// cleared once its presets are safely on disk, so an unwritable directory
/// leaves the old config untouched and the next start tries again.
pub fn migrate_inline(config: &mut crate::config::Config) -> bool {
    if config.legacy_presets.is_empty() {
        return false;
    }
    let mut store = Store::open();
    let mut moved = 0usize;
    let mut failed = false;
    for preset in std::mem::take(&mut config.legacy_presets) {
        if store.taken(&preset.name) {
            continue; // already split out by an earlier run
        }
        match store.add(&preset.name, &preset.settings) {
            Ok(_) => moved += 1,
            Err(error) => {
                eprintln!("[presets] could not migrate {:?}: {error}", preset.name);
                config.legacy_presets.push(preset);
                failed = true;
            }
        }
    }
    if moved > 0 {
        eprintln!(
            "[presets] moved {moved} preset(s) into {}",
            store.dir().display()
        );
    }
    !failed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> Store {
        use std::sync::atomic::{AtomicU32, Ordering};
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "surfboard-presets-{}-{tag}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        Store::with_dir(dir)
    }

    fn settings(icon_size: f64) -> DockSettings {
        let mut settings = DockSettings::default();
        settings.layout.icon_size = icon_size;
        settings
    }

    #[test]
    fn a_missing_directory_is_an_empty_store_not_a_broken_one() {
        let mut store = scratch("missing");
        assert!(store.entries().is_empty());
        assert!(store.names().is_empty());
    }

    #[test]
    fn saving_round_trips_through_the_directory() {
        let mut store = scratch("save");
        assert_eq!(store.save("Night", &settings(64.0)).unwrap(), "Night");
        assert_eq!(store.names(), vec!["Night".to_string()]);
        assert_eq!(store.settings("Night").unwrap().layout.icon_size, 64.0);

        // A second store over the same directory sees it: the files are the list
        let mut reopened = Store::with_dir(store.dir().to_path_buf());
        assert_eq!(reopened.names(), vec!["Night".to_string()]);
    }

    #[test]
    fn saving_an_existing_name_replaces_it_in_place() {
        let mut store = scratch("replace");
        store.save("Night", &settings(64.0)).unwrap();
        let path = store.entries()[0].path.clone();
        // case-insensitive, and the name the user already knows is kept
        assert_eq!(store.save("night", &settings(30.0)).unwrap(), "Night");
        assert_eq!(store.entries().len(), 1);
        assert_eq!(store.entries()[0].path, path);
        assert_eq!(store.settings("Night").unwrap().layout.icon_size, 30.0);
    }

    #[test]
    fn imports_refuse_a_taken_name_and_auto_resolve_instead() {
        let mut store = scratch("import");
        store.save("Night", &settings(64.0)).unwrap();
        assert_eq!(
            store.add("night", &settings(20.0)),
            Err(StoreError::NameTaken("night".into()))
        );
        assert_eq!(store.add("  ", &settings(20.0)), Err(StoreError::InvalidName));
        assert_eq!(store.unique_name("Night"), "Night (2)");
        store.add("Night (2)", &settings(20.0)).unwrap();
        assert_eq!(store.unique_name("Night"), "Night (3)");
        assert_eq!(store.names().len(), 2);
    }

    #[test]
    fn hostile_names_become_safe_distinct_files() {
        let mut store = scratch("names");
        store.save("a/b", &settings(40.0)).unwrap();
        store.save("a-b", &settings(50.0)).unwrap();
        let files: Vec<String> = store
            .entries()
            .iter()
            .map(|e| e.path.file_name().unwrap().to_string_lossy().into())
            .collect();
        assert_eq!(files.len(), 2, "distinct names never share a file");
        assert!(files.iter().all(|f| !f.contains('/')));
        // the names survive intact inside the files
        assert_eq!(store.settings("a/b").unwrap().layout.icon_size, 40.0);
        assert_eq!(store.settings("a-b").unwrap().layout.icon_size, 50.0);
    }

    #[test]
    fn removing_deletes_the_file_and_unknown_names_are_not_errors() {
        let mut store = scratch("remove");
        store.save("Night", &settings(64.0)).unwrap();
        let path = store.entries()[0].path.clone();
        assert_eq!(store.remove("Night"), Ok(true));
        assert!(!path.exists());
        assert!(store.entries().is_empty());
        assert_eq!(store.remove("Night"), Ok(false));
    }

    #[test]
    fn foreign_json_in_the_folder_is_ignored_not_imported() {
        let mut store = scratch("foreign");
        store.save("Night", &settings(64.0)).unwrap();
        std::fs::write(store.dir().join("notes.json"), r#"{"hello":"world"}"#).unwrap();
        std::fs::write(store.dir().join("readme.txt"), "not json at all").unwrap();
        store.rescan();
        assert_eq!(store.names(), vec!["Night".to_string()]);
    }

    #[test]
    fn a_file_dropped_in_by_hand_shows_up_on_the_next_scan() {
        let mut store = scratch("dropin");
        store.save("Night", &settings(64.0)).unwrap();
        std::fs::write(
            store.dir().join("gift.surfboard.json"),
            crate::preset_file::encode("Gift", &settings(72.0)),
        )
        .unwrap();
        assert_eq!(store.names(), vec!["Night".to_string()], "stale until rescan");
        store.rescan();
        assert_eq!(store.names(), vec!["Gift".to_string(), "Night".to_string()]);
        assert_eq!(store.settings("Gift").unwrap().layout.icon_size, 72.0);
    }
}
