//! Canonical validation and insertion for external pin requests.
//!
//! Drag-and-drop and the D-Bus control endpoint both accept command-line style
//! local paths or `file://` URIs.  Keep every filesystem, desktop-entry, and
//! duplicate check here so those entry points cannot drift apart.

use std::collections::HashSet;
use std::path::Path;

use gtk4::gio;
use gtk4::gio::prelude::{AppInfoExt, FileExt};
use gtk4::glib;

use crate::pins::{self, Pin};

const MAX_TARGET_CHARS: usize = 16 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PinBatch {
    /// Stable ids of pins created by this operation (used by the drop animation).
    pub added_pin_ids: Vec<String>,
    /// App ids or canonical folder paths created (legacy D-Bus field name).
    pub added_app_ids: Vec<String>,
    /// App ids or canonical folder paths already pinned.
    pub already_app_ids: Vec<String>,
}

impl PinBatch {
    pub fn changed(&self) -> bool {
        !self.added_pin_ids.is_empty()
    }
}

/// Summary of the notification for a refused drop or a stack's Add to Dock.
pub const REFUSED: &str = "Couldn't add to the Dock";

/// Why a request pinned nothing: `Display` is the D-Bus error, `notice` the
/// body of the notification after a drop or a stack's Add to Dock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinError {
    /// The target that failed, when one did.
    target: Option<String>,
    reason: String,
}

impl PinError {
    /// The target refused, when one was, and why: what `surfboard --pin`
    /// prints.
    pub fn target(&self) -> Option<&str> {
        self.target.as_deref()
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }

    pub fn notice(&self) -> String {
        match &self.target {
            Some(target) => format!("“{}”: {}.", target_label(target), self.reason),
            None => self.reason.clone(),
        }
    }
}

impl std::fmt::Display for PinError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.target {
            Some(target) => write!(f, "{}: {}", quoted_target(target), self.reason),
            None => f.write_str(&self.reason),
        }
    }
}

impl From<String> for PinError {
    fn from(reason: String) -> Self {
        Self {
            target: None,
            reason,
        }
    }
}

/// Where Add to Dock from a stack puts an app: after the last pin before the
/// first separator, or at the end of a dock without one.
pub fn menu_position(pins: &[Pin]) -> Option<usize> {
    pins.iter().position(|pin| pin.kind == "separator")
}

/// Validate all external targets, remove aliases/repeats within the request,
/// insert any missing app/folder pins, and persist once. Validation is atomic: an
/// invalid target leaves the pin list untouched. The D-Bus endpoint
/// (`surfboard --pin`) takes this.
/// `defaults` is Settings → Stacks → New folders: what a newly pinned folder
/// opens as and how it sorts. Fan by Date Modified is what a pin without
/// stored settings shows anyway.
pub fn pin_targets(
    targets: &[String],
    current: &mut Vec<Pin>,
    at: Option<usize>,
    defaults: &crate::config::stacks::PinDefaults,
) -> Result<PinBatch, PinError> {
    let (candidates, refused) = validate(targets, defaults)?;
    if let Some(error) = refused.into_iter().next() {
        return Err(error);
    }
    commit(candidates, current, at)
}

/// A drop on the dock or a stack's Add to Dock: everything that can be pinned
/// is, and the rest come back refused, for one notification
/// (`refusal_notice`) instead of refusing the whole drop.
pub fn pin_available(
    targets: &[String],
    current: &mut Vec<Pin>,
    at: Option<usize>,
    defaults: &crate::config::stacks::PinDefaults,
) -> Result<(PinBatch, Vec<PinError>), PinError> {
    let (candidates, refused) = validate(targets, defaults)?;
    Ok((commit(candidates, current, at)?, refused))
}

/// The pins the targets make, in order without repeats or aliases, and the
/// targets refused, each with its reason.
fn validate(
    targets: &[String],
    defaults: &crate::config::stacks::PinDefaults,
) -> Result<(Vec<Pin>, Vec<PinError>), PinError> {
    if targets.is_empty() {
        return Err("No folders or desktop files were provided"
            .to_string()
            .into());
    }

    let mut seen = HashSet::new();
    let mut candidates = Vec::new();
    let mut refused = Vec::new();
    for target in targets {
        let pin = match pin_from_target(target) {
            Ok(pin) => with_defaults(pin, defaults),
            Err(reason) => {
                refused.push(PinError {
                    target: Some(target.clone()),
                    reason,
                });
                continue;
            }
        };
        let key = (
            pin.kind.clone(),
            pin.folder_path().or(pin.app_id()).unwrap().to_string(),
        );
        if seen.insert(key) {
            candidates.push(pin);
        }
    }
    Ok((candidates, refused))
}

fn commit(candidates: Vec<Pin>, current: &mut Vec<Pin>, at: Option<usize>) -> Result<PinBatch, PinError> {
    let mut next = current.clone();
    let result = insert_pins(candidates, &mut next, at);
    if result.changed() {
        pins::save_checked(&next)?;
        *current = next;
    }
    Ok(result)
}

/// One notification body for every target a drop could not pin: the files
/// grouped by reason, a line each, three named per reason and the rest
/// counted.
pub fn refusal_notice(refused: &[PinError]) -> String {
    let mut groups: Vec<(&str, Vec<String>)> = Vec::new();
    for error in refused {
        let label = error.target.as_deref().map(target_label);
        match groups.iter_mut().find(|(reason, _)| *reason == error.reason) {
            Some((_, labels)) => labels.extend(label),
            None => groups.push((&error.reason, label.into_iter().collect())),
        }
    }
    groups
        .iter()
        .map(|(reason, labels)| {
            let named: Vec<String> = labels.iter().take(3).map(|label| format!("“{label}”")).collect();
            let names = match (named.as_slice(), labels.len()) {
                ([], _) => return reason.to_string(),
                ([one], 1) => one.clone(),
                (named, count) if count > named.len() => {
                    format!("{} and {} more", named.join(", "), count - named.len())
                }
                (named, _) => format!(
                    "{} and {}",
                    named[..named.len() - 1].join(", "),
                    named[named.len() - 1]
                ),
            };
            format!("{names}: {reason}.")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn with_defaults(mut pin: Pin, defaults: &crate::config::stacks::PinDefaults) -> Pin {
    let settings = crate::stack_settings::Settings {
        view: defaults.view,
        limit: None,
        sort: defaults.sort,
        reversed: false,
    };
    if pin.kind == "folder" && settings != Default::default() {
        pin.stack = Some(settings);
    }
    pin
}

fn insert_pins(candidates: Vec<Pin>, current: &mut Vec<Pin>, at: Option<usize>) -> PinBatch {
    let mut result = PinBatch::default();
    let mut position = at.map(|index| index.min(current.len()));
    for pin in candidates {
        let target = pin.folder_path().or(pin.app_id()).unwrap().to_string();
        let duplicate = current.iter().any(|existing| {
            if pin.kind == "folder" {
                existing.folder_path() == Some(target.as_str())
            } else {
                pins::is_default_app_pin_for(existing, &target)
            }
        });
        if duplicate {
            result.already_app_ids.push(target);
            continue;
        }
        result.added_pin_ids.push(pin.id.clone());
        result.added_app_ids.push(target);
        match position {
            Some(index) => {
                current.insert(index, pin);
                position = Some(index + 1);
            }
            None => current.push(pin),
        }
    }
    result
}

#[cfg(test)]
fn insert_app_ids(app_ids: Vec<String>, current: &mut Vec<Pin>, at: Option<usize>) -> PinBatch {
    insert_pins(
        app_ids.iter().map(|id| pins::app_pin(id)).collect(),
        current,
        at,
    )
}

fn pin_from_target(target: &str) -> Result<Pin, String> {
    if target.trim().is_empty() {
        return Err("target is empty".to_string());
    }
    if target.chars().count() > MAX_TARGET_CHARS {
        return Err("target is too long".to_string());
    }
    if target.contains('\0') {
        return Err("target contains a NUL byte".to_string());
    }

    // `for_commandline_arg` deliberately accepts both the `%U` values supplied
    // by Dolphin and ordinary paths passed to `--pin` by a shell.
    let file = gio::File::for_commandline_arg(target);
    let path = file
        .path()
        .ok_or_else(|| "only local paths and file:// URIs are supported".to_string())?;
    if path.is_dir() {
        let path = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
        let path = path.to_str().ok_or("Folder path is not valid UTF-8")?;
        return Ok(pins::folder_pin(path));
    }
    desktop_app_id(&path).map(|id| pins::app_pin(&id))
}

fn desktop_app_id(path: &Path) -> Result<String, String> {
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("the file cannot be read ({error})"))?;
    if !metadata.is_file() {
        return Err("not a regular file".to_string());
    }

    let desktop_id = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(".desktop"))
        .filter(|id| !id.is_empty())
        .map(|id| format!("{id}.desktop"))
        .ok_or_else(|| "only folders and apps can go in the Dock".to_string())?;

    // An app whose TryExec program is gone is not installed, wherever its
    // launcher sits: GIO refuses it as KService does, and so must the
    // applications-folder fallback below.
    if let Some(program) = missing_program(path) {
        return Err(format!("its program, {program}, isn't installed"));
    }

    // Parse the selected file as well as resolving its id. A renamed text file
    // cannot impersonate an installed launcher, while copies/symlinks of a real
    // launcher (for example on the Desktop) remain useful.
    let canonical_id = match gio::DesktopAppInfo::from_filename(path) {
        Some(_) => gio::DesktopAppInfo::new(&desktop_id)
            .ok_or_else(|| "no installed app has this file name".to_string())?
            .id()
            .map(|id| id.to_string())
            .unwrap_or(desktop_id),
        // GLib rejects any entry whose first group isn't [Desktop Entry], and
        // KDE's KConfig writeback sorts groups alphabetically — an edited entry
        // can legally open with [Desktop Action …] and turn GIO-invisible while
        // KService still parses and launches it. Accept such files, but only
        // when they actually live in an XDG applications directory.
        None => {
            let installed = std::fs::canonicalize(path)
                .ok()
                .filter(|target| in_applications_dir(target))
                .ok_or_else(|| "not a valid app launcher".to_string())?;
            let keyfile = glib::KeyFile::new();
            keyfile
                .load_from_file(&installed, glib::KeyFileFlags::NONE)
                .map_err(|_| "not a valid app launcher".to_string())?;
            if !entry_is_launchable(&keyfile) {
                return Err("not a valid app launcher".to_string());
            }
            desktop_id
        }
    };
    canonical_id
        .strip_suffix(".desktop")
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .ok_or_else(|| "installed launcher has an invalid desktop id".to_string())
}

/// The program a launcher's `TryExec` names when it cannot be found.
fn missing_program(path: &Path) -> Option<String> {
    let keyfile = glib::KeyFile::new();
    keyfile
        .load_from_file(path, glib::KeyFileFlags::NONE)
        .ok()?;
    let program = keyfile.string("Desktop Entry", "TryExec").ok()?;
    let program = program.trim();
    (!program.is_empty() && glib::find_program_in_path(program).is_none())
        .then(|| program.to_string())
}

fn in_applications_dir(target: &Path) -> bool {
    let mut dirs = vec![glib::user_data_dir()];
    dirs.extend(glib::system_data_dirs());
    dirs.into_iter()
        .filter_map(|dir| std::fs::canonicalize(dir.join("applications")).ok())
        .any(|dir| target.starts_with(dir))
}

fn entry_is_launchable(keyfile: &glib::KeyFile) -> bool {
    let string = |key: &str| keyfile.string("Desktop Entry", key).ok();
    string("Type").as_deref() == Some("Application")
        && string("Name").is_some_and(|name| !name.trim().is_empty())
        && (string("Exec").is_some_and(|exec| !exec.trim().is_empty())
            || keyfile
                .boolean("Desktop Entry", "DBusActivatable")
                .unwrap_or(false))
}

/// The file name, as a notice names the file the user dragged or picked.
fn target_label(target: &str) -> String {
    let name = gio::File::for_commandline_arg(target)
        .basename()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| target.to_string());
    let mut short: String = name.chars().take(60).collect();
    if name.chars().count() > 60 {
        short.push('…');
    }
    short
}

fn quoted_target(target: &str) -> String {
    let mut short: String = target.chars().take(160).collect();
    if target.chars().count() > 160 {
        short.push('…');
    }
    format!("{short:?}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(id: &str, app_id: &str) -> Pin {
        let mut pin = pins::app_pin(app_id);
        pin.id = id.to_string();
        pin
    }

    #[test]
    fn insertion_deduplicates_existing_pins_and_preserves_batch_order() {
        let mut current = vec![pin("first", "org.example.First")];
        let result = insert_app_ids(
            vec![
                "org.example.New".to_string(),
                "org.example.First".to_string(),
                "org.example.Last".to_string(),
            ],
            &mut current,
            Some(0),
        );

        assert_eq!(
            current
                .iter()
                .filter_map(|pin| pin.app_id())
                .collect::<Vec<_>>(),
            vec!["org.example.New", "org.example.Last", "org.example.First"]
        );
        assert_eq!(
            result.added_app_ids,
            vec!["org.example.New", "org.example.Last"]
        );
        assert_eq!(result.already_app_ids, vec!["org.example.First"]);
    }

    #[test]
    fn custom_match_pin_does_not_hide_the_default_launcher_slot() {
        let mut custom = pin("custom", "org.example.App");
        custom.match_spec = Some(crate::pins::MatchSpec {
            rules: vec![crate::pins::MatchRule {
                field: crate::pins::MatchField::Title,
                op: crate::pins::MatchOp::Contains,
                value: "Editor".to_string(),
            }],
            mode: crate::pins::MatchMode::Any,
            priority: 0,
            launch_timeout_ms: crate::pins::DEFAULT_LAUNCH_TIMEOUT_MS,
        });
        let mut current = vec![custom];

        let result = insert_app_ids(vec!["org.example.App".to_string()], &mut current, None);

        assert_eq!(result.added_app_ids, vec!["org.example.App"]);
        assert_eq!(current.len(), 2);
    }

    #[test]
    fn quoted_target_is_bounded() {
        let target = "x".repeat(300);
        assert!(quoted_target(&target).chars().count() < 170);
    }

    #[test]
    fn kde_sorted_entries_still_validate() {
        // KConfig writeback puts [Desktop Action …] groups before
        // [Desktop Entry]; the tolerant path must accept those.
        let keyfile = glib::KeyFile::new();
        keyfile
            .load_from_data(
                "[Desktop Action quit]\nExec=Telegram -quit\n\n\
                 [Desktop Entry]\nType=Application\nName=Telegram\nExec=Telegram -- %u\n",
                glib::KeyFileFlags::NONE,
            )
            .unwrap();
        assert!(entry_is_launchable(&keyfile));

        let link = glib::KeyFile::new();
        link.load_from_data(
            "[Desktop Entry]\nType=Link\nName=Somewhere\nURL=https://example.org\n",
            glib::KeyFileFlags::NONE,
        )
        .unwrap();
        assert!(!entry_is_launchable(&link));

        let execless = glib::KeyFile::new();
        execless
            .load_from_data(
                "[Desktop Entry]\nType=Application\nName=Ghost\n",
                glib::KeyFileFlags::NONE,
            )
            .unwrap();
        assert!(!entry_is_launchable(&execless));
    }

    #[test]
    fn directories_are_rejected_before_desktop_lookup() {
        assert_eq!(
            desktop_app_id(Path::new("/tmp")).unwrap_err(),
            "not a regular file"
        );
    }

    #[test]
    fn new_folder_pins_open_as_the_default_view_and_sort() {
        use crate::config::stacks::PinDefaults;
        use crate::stack_settings::{Sort, View};
        let folder = pins::folder_pin("/tmp");
        let defaults = |view, sort| PinDefaults {
            view,
            sort,
            ..Default::default()
        };
        assert!(
            with_defaults(folder.clone(), &defaults(View::Fan, Sort::Modified))
                .stack
                .is_none()
        );
        let grid = with_defaults(folder.clone(), &defaults(View::Grid, Sort::Modified))
            .stack
            .unwrap();
        assert_eq!(
            (grid.view, grid.limit, grid.sort),
            (View::Grid, None, Sort::Modified)
        );
        let added = with_defaults(folder, &defaults(View::Fan, Sort::Added))
            .stack
            .unwrap();
        assert_eq!(
            (added.view, added.limit, added.sort),
            (View::Fan, None, Sort::Added)
        );
        assert!(with_defaults(
            pins::app_pin("org.kde.dolphin"),
            &defaults(View::Grid, Sort::Kind)
        )
        .stack
        .is_none());
    }

    #[test]
    fn folder_paths_uris_and_symlinks_deduplicate_without_becoming_apps() {
        let root =
            std::env::temp_dir().join(format!("surfboard-folder-pins-{}", std::process::id()));
        let folder = root.join("spaces ' and # ü");
        std::fs::create_dir_all(&folder).unwrap();
        let alias = root.join("alias");
        std::os::unix::fs::symlink(&folder, &alias).unwrap();
        let uri = gio::File::for_path(&folder).uri().to_string();
        let candidates = vec![
            pin_from_target(folder.to_str().unwrap()).unwrap(),
            pin_from_target(&uri).unwrap(),
            pin_from_target(alias.to_str().unwrap()).unwrap(),
        ];
        let mut current = vec![pins::app_pin("org.kde.dolphin")];
        let result = insert_pins(candidates, &mut current, Some(0));
        assert_eq!(current.len(), 2);
        assert_eq!(result.added_pin_ids.len(), 1);
        assert_eq!(result.already_app_ids.len(), 2);
        assert_eq!(current[0].folder_path(), folder.to_str());
        assert!(current[0].app_id().is_none());
        let round_trip: Pin =
            serde_json::from_str(&serde_json::to_string(&current[0]).unwrap()).unwrap();
        assert_eq!(round_trip.id, current[0].id);
        assert_eq!(round_trip.folder_path(), folder.to_str());
        assert!(pin_from_target("https://example.com/folder").is_err());
        assert!(pin_from_target(root.join("missing").to_str().unwrap()).is_err());
        // Validation is all-or-nothing and never persists a partially valid batch.
        let before = serde_json::to_string(&current).unwrap();
        assert!(pin_targets(
            &[uri, root.join("missing").to_string_lossy().into_owned()],
            &mut current,
            None,
            &Default::default(),
        )
        .is_err());
        assert_eq!(serde_json::to_string(&current).unwrap(), before);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stack_additions_land_before_the_first_separator() {
        let mut current = vec![
            pin("a", "org.example.A"),
            pins::folder_pin("/tmp"),
            pins::separator_pin(),
            pin("b", "org.example.B"),
            pins::separator_pin(),
        ];
        let at = menu_position(&current);
        assert_eq!(at, Some(2));
        insert_app_ids(vec!["org.example.New".to_string()], &mut current, at);
        assert_eq!(current[2].app_id(), Some("org.example.New"));
        assert_eq!(current[3].kind, "separator");

        let mut plain = vec![pin("a", "org.example.A"), pins::folder_pin("/tmp")];
        assert_eq!(menu_position(&plain), None);
        insert_app_ids(vec!["org.example.New".to_string()], &mut plain, None);
        assert_eq!(plain[2].app_id(), Some("org.example.New"));
    }

    #[test]
    fn a_drop_pins_what_it_can_and_refuses_the_rest_by_name() {
        let root = std::env::temp_dir().join(format!("surfboard-pin-partial-{}", std::process::id()));
        let folder = root.join("Folder");
        std::fs::create_dir_all(&folder).unwrap();
        let text = root.join("notes.txt");
        std::fs::write(&text, "notes\n").unwrap();
        let uri = |path: &Path| gio::File::for_path(path).uri().to_string();
        let targets = vec![
            uri(&text),
            uri(&folder),
            folder.to_string_lossy().into_owned(),
            uri(&root.join("missing")),
        ];
        let (candidates, refused) = validate(&targets, &Default::default()).unwrap();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].folder_path(), folder.to_str());
        assert_eq!(
            refused.iter().map(|error| error.target.clone().unwrap()).collect::<Vec<_>>(),
            vec![uri(&text), uri(&root.join("missing"))]
        );
        // The D-Bus endpoint still refuses the whole request, at its first refusal.
        let error = pin_targets(&targets, &mut Vec::new(), None, &Default::default()).unwrap_err();
        assert_eq!(error, refused[0]);
        // Nothing pinnable: no change, so nothing is saved, and every refusal returns.
        let mut current = vec![pins::app_pin("org.kde.dolphin")];
        let (batch, refused) =
            pin_available(&[uri(&text), uri(&root.join("missing"))], &mut current, None, &Default::default())
                .unwrap();
        assert!(!batch.changed());
        assert_eq!(refused.len(), 2);
        assert_eq!(current.len(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn one_notice_groups_the_refused_files_by_reason() {
        let refusal = |name: &str, reason: &str| PinError {
            target: Some(format!("file:///tmp/{name}")),
            reason: reason.to_string(),
        };
        let only = "only folders and apps can go in the Dock";
        let not_installed = "no installed app has this file name";
        // One refusal reads as it always has.
        let one = [refusal("notes.txt", only)];
        assert_eq!(refusal_notice(&one), one[0].notice());
        assert_eq!(
            refusal_notice(&[refusal("a.txt", only), refusal("copy.desktop", not_installed), refusal("b.png", only)]),
            "“a.txt” and “b.png”: only folders and apps can go in the Dock.\n\
             “copy.desktop”: no installed app has this file name."
        );
        let five: Vec<_> = ["a", "b", "c", "d", "e"].iter().map(|name| refusal(name, only)).collect();
        assert_eq!(
            refusal_notice(&five),
            "“a”, “b”, “c” and 2 more: only folders and apps can go in the Dock."
        );
        assert_eq!(
            refusal_notice(&five[..3]),
            "“a”, “b” and “c”: only folders and apps can go in the Dock."
        );
    }

    #[test]
    fn refusals_name_the_file_and_the_reason() {
        let root =
            std::env::temp_dir().join(format!("surfboard-pin-refusals-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let text = root.join("notes.txt");
        std::fs::write(&text, "notes\n").unwrap();
        // A launcher copied under a name no installed app has.
        let launcher = root.join("surfboard-test-not-an-installed-app.desktop");
        std::fs::write(
            &launcher,
            "[Desktop Entry]\nType=Application\nName=Copy\nExec=true\n",
        )
        .unwrap();
        let gone = root.join("gone.desktop");
        std::fs::write(
            &gone,
            "[Desktop Entry]\nType=Application\nName=Gone\nExec=gone\nTryExec=/nonexistent/surfboard-gone\n",
        )
        .unwrap();
        let refuse = |path: &Path| {
            let uri = gio::File::for_path(path).uri().to_string();
            pin_targets(&[uri], &mut Vec::new(), None, &Default::default()).unwrap_err()
        };

        let error = refuse(&text);
        assert_eq!(
            error.notice(),
            "“notes.txt”: only folders and apps can go in the Dock."
        );
        assert!(error
            .to_string()
            .ends_with("notes.txt\": only folders and apps can go in the Dock"));
        assert_eq!(
            refuse(&launcher).notice(),
            "“surfboard-test-not-an-installed-app.desktop”: no installed app has this file name."
        );
        assert_eq!(
            refuse(&gone).notice(),
            "“gone.desktop”: its program, /nonexistent/surfboard-gone, isn't installed."
        );
        let long = root.join(format!("{}.desktop", "x".repeat(80)));
        std::fs::write(
            &long,
            "[Desktop Entry]\nType=Application\nName=Long\nExec=true\n",
        )
        .unwrap();
        assert!(refuse(&long)
            .notice()
            .starts_with(&format!("“{}…”: ", "x".repeat(60))));
        std::fs::remove_dir_all(root).unwrap();
    }
}
