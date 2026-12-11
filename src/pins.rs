use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;

use crate::wl::Task;

const PINS_VERSION: u32 = 2;
pub const DEFAULT_LAUNCH_TIMEOUT_MS: u64 = 15_000;
pub const MAX_PORTABLE_PINS: usize = 256;
// Leave ample headroom beneath the 4 MiB import limit when several pins use
// self-contained icon overrides. Oversized overrides simply fall back to the
// recipient's app icon.
const MAX_PORTABLE_ICON_BYTES: usize = 2 * 1024 * 1024;

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Pin {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<crate::stack_settings::Settings>,
    pub id: String,
    #[serde(default = "default_pin_kind")]
    pub kind: String,
    #[serde(default)]
    pub source: PinSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<IconOverride>,
    #[serde(default, rename = "match", skip_serializing_if = "Option::is_none")]
    pub match_spec: Option<MatchSpec>,
}

/// The pin subset that can travel inside a preset export. Runtime ids are
/// deliberately absent: an import receives fresh ids, so it cannot collide
/// with pins already on the recipient's dock. `app_id` is the desktop-file id,
/// not a filesystem path.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct PortablePin {
    #[serde(default = "default_pin_kind")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<IconOverride>,
    #[serde(default, rename = "match", skip_serializing_if = "Option::is_none")]
    pub match_spec: Option<MatchSpec>,
}

#[derive(Clone)]
pub struct PreparedPinImport {
    pub pins: Vec<Pin>,
    pub source_count: usize,
    pub unavailable: usize,
    pub invalid: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinImportMode {
    Merge,
    Replace,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PinImportResult {
    pub applied: usize,
    pub duplicates: usize,
}

impl Pin {
    pub fn app_id(&self) -> Option<&str> {
        (self.kind == "app")
            .then_some(self.source.app_id.as_deref())
            .flatten()
    }

    pub fn folder_path(&self) -> Option<&str> {
        (self.kind == "folder")
            .then_some(self.source.path.as_deref())
            .flatten()
    }

    pub fn launch_timeout_ms(&self) -> u64 {
        self.match_spec
            .as_ref()
            .map(|spec| spec.launch_timeout_ms)
            .unwrap_or(DEFAULT_LAUNCH_TIMEOUT_MS)
            .clamp(1_000, 120_000)
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct IconOverride {
    #[serde(default)]
    pub src: IconSource,
    #[serde(default)]
    pub value: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IconSource {
    Path,
    Theme,
    Dataurl,
    #[default]
    #[serde(other)]
    Unknown,
}

impl IconSource {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "path" => Ok(Self::Path),
            "theme" => Ok(Self::Theme),
            "dataurl" => Ok(Self::Dataurl),
            _ => Err("Unsupported icon source".to_string()),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Path => "path",
            Self::Theme => "theme",
            Self::Dataurl => "dataurl",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Default)]
pub struct PinSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct MatchSpec {
    #[serde(default)]
    pub rules: Vec<MatchRule>,
    #[serde(default)]
    pub mode: MatchMode,
    #[serde(default)]
    pub priority: i32,
    #[serde(default = "default_launch_timeout_ms")]
    pub launch_timeout_ms: u64,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct MatchRule {
    #[serde(default)]
    pub field: MatchField,
    #[serde(default)]
    pub op: MatchOp,
    #[serde(default)]
    pub value: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MatchField {
    #[default]
    AppId,
    Title,
    Pid,
    ResourceName,
    ProcessName,
    Executable,
    Command,
    Cgroup,
    #[serde(other)]
    Unknown,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MatchOp {
    #[default]
    Eq,
    Contains,
    Regex,
    #[serde(other)]
    Unknown,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MatchMode {
    #[default]
    Any,
    All,
}

#[derive(serde::Serialize)]
pub struct PinDto {
    pub stack: Option<crate::stack_settings::Settings>,
    pub folder_path: Option<String>,
    pub id: String,
    pub kind: String,
    pub app_id: Option<String>,
    pub name: String,
    pub icon: Option<String>,
    pub desktop_actions: Vec<DesktopActionDto>,
    /// Gates the Places submenu (slice 4); static per desktop entry.
    pub is_file_manager: bool,
    /// `SingleMainWindow=true` in the entry: launch verb reads "Open".
    #[serde(default)]
    pub single_main_window: bool,
    pub name_override: Option<String>,
    pub icon_override: Option<IconOverride>,
    pub icon_error: Option<String>,
    pub match_spec: Option<MatchSpec>,
    pub launch_timeout_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch_exec: Option<String>,
}

#[derive(serde::Serialize)]
pub struct DesktopActionDto {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

#[derive(serde::Serialize)]
pub struct TaskDto<'a> {
    pub uuid: &'a str,
    pub title: &'a str,
    pub app_id: &'a str,
    pub pid: Option<u32>,
    pub resource_name: &'a str,
    pub process_name: &'a str,
    pub executable: &'a str,
    pub command: &'a str,
    pub cgroup: &'a str,
    pub active: bool,
    pub minimized: bool,
    // window-control state + capability gating for the context menu (slice 2);
    // exploded from wl::Task.state so the frontend never parses the bitfield.
    pub maximized: bool,
    pub fullscreen: bool,
    pub keep_above: bool,
    pub keep_below: bool,
    pub on_all_desktops: bool,
    pub closeable: bool,
    pub minimizable: bool,
    pub maximizable: bool,
    pub fullscreenable: bool,
    pub movable: bool,
    pub resizable: bool,
    pub vd_changeable: bool,
    /// Virtual-desktop ids the window is on (empty = all desktops).
    pub desktops: &'a [String],
    /// Activity ids the window is on (empty = all activities).
    pub activities: &'a [String],
    pub matched_pin_id: Option<&'a str>,
}

impl<'a> TaskDto<'a> {
    pub fn new(task: &'a Task, matcher: &'a PinMatcher) -> Self {
        use crate::wl::{
            STATE_CLOSEABLE, STATE_FULLSCREEN, STATE_FULLSCREENABLE, STATE_KEEP_ABOVE,
            STATE_KEEP_BELOW, STATE_MAXIMIZABLE, STATE_MAXIMIZED, STATE_MINIMIZABLE, STATE_MOVABLE,
            STATE_ON_ALL_DESKTOPS, STATE_RESIZABLE, STATE_VD_CHANGEABLE,
        };
        let has = |bit: u32| task.state & bit != 0;
        Self {
            uuid: &task.uuid,
            title: &task.title,
            app_id: &task.app_id,
            pid: task.pid,
            resource_name: &task.resource_name,
            process_name: &task.process.name,
            executable: &task.process.executable,
            command: &task.process.command,
            cgroup: &task.process.cgroup,
            active: task.active,
            minimized: task.minimized,
            maximized: has(STATE_MAXIMIZED),
            fullscreen: has(STATE_FULLSCREEN),
            keep_above: has(STATE_KEEP_ABOVE),
            keep_below: has(STATE_KEEP_BELOW),
            // the protocol treats "on no desktop" as on all of them
            on_all_desktops: has(STATE_ON_ALL_DESKTOPS) || task.desktops.is_empty(),
            closeable: has(STATE_CLOSEABLE),
            minimizable: has(STATE_MINIMIZABLE),
            maximizable: has(STATE_MAXIMIZABLE),
            fullscreenable: has(STATE_FULLSCREENABLE),
            movable: has(STATE_MOVABLE),
            resizable: has(STATE_RESIZABLE),
            vd_changeable: has(STATE_VD_CHANGEABLE),
            desktops: &task.desktops,
            activities: &task.activities,
            matched_pin_id: matcher.matched_pin_id(task),
        }
    }
}

pub struct PinMatcher {
    pins: Vec<CompiledPin>,
}

struct CompiledPin {
    id: String,
    priority: i32,
    mode: MatchMode,
    rules: Vec<CompiledRule>,
    /// Spec-less app pins keep their identity for the fallback bridge
    /// (all fields pre-normalized).
    implicit: Option<ImplicitIdentity>,
}

struct ImplicitIdentity {
    app_id: String,
    wm_class: Option<String>,
    match_exec_alias: Option<String>,
}

struct CompiledRule {
    field: MatchField,
    op: CompiledOp,
}

enum CompiledOp {
    Eq(String),
    Contains(String),
    Regex(Option<Regex>),
    Invalid,
}

impl PinMatcher {
    pub fn new(pins: &[Pin]) -> Self {
        Self::with_identity(pins, crate::apps::entry_identity)
    }

    /// `identity` supplies each spec-less pin's desktop-entry hints; split out
    /// so tests can inject fixed identities instead of reading installed files.
    fn with_identity(
        pins: &[Pin],
        identity: impl Fn(&str) -> crate::apps::EntryIdentity,
    ) -> Self {
        let mut pins: Vec<CompiledPin> = pins
            .iter()
            .filter_map(|pin| CompiledPin::from_pin(pin, &identity))
            .collect();
        pins.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
        Self { pins }
    }

    pub fn matched_pin_id<'a>(&'a self, task: &Task) -> Option<&'a str> {
        self.pins
            .iter()
            .find(|pin| pin.matches(task))
            .or_else(|| self.fallback_pin(task))
            .map(|pin| pin.id.as_str())
    }

    /// Bridge desktop-file ids to the Wayland app_ids windows actually report:
    /// `org.telegram` pin vs `org.telegram.desktop` window, `youtube-music` vs
    /// `com.github.th_ch.youtube_music`, `org.upscayl.Upscayl` vs `Upscayl`.
    /// Only spec-less pins participate, only after every exact and custom rule
    /// missed, and stronger bridges are tried across all pins before weaker
    /// ones so an id drift on one pin can never steal a window from a better
    /// candidate further down. Tiers: normalized app-id equality, the entry's
    /// declared StartupWMClass, resource_name, reverse-DNS last segment, and
    /// the entry's Exec argv0 vs the window's process — the Wayland-relevant
    /// modalities of Plasma's libtaskmanager, minus its localized-Name match.
    /// The Exec tier is skipped when a desktop entry declares a distinct
    /// StartupWMClass (browser PWAs/profiles share their host executable) or an
    /// explicit host alias (KCM launchers route into System Settings but do not
    /// own its window).
    fn fallback_pin(&self, task: &Task) -> Option<&CompiledPin> {
        let window = normalize_id(&task.app_id);
        let resource = normalize_id(&task.resource_name);
        let exe_base = normalize_id(task.process.executable.rsplit('/').next().unwrap_or(""));
        let proc_name = normalize_id(&task.process.name);
        for tier in 0..5 {
            let found = self.pins.iter().find(|pin| {
                let Some(identity) = pin.implicit.as_ref() else {
                    return false;
                };
                let pinned = identity.app_id.as_str();
                match tier {
                    0 => !window.is_empty() && window == pinned,
                    1 => identity.wm_class.as_deref().is_some_and(|wm| {
                        (!window.is_empty() && wm == window)
                            || (!resource.is_empty() && wm == resource)
                    }),
                    2 => !resource.is_empty() && resource == pinned,
                    3 => {
                        last_id_segment(&window) == Some(pinned)
                            || (!window.is_empty()
                                && last_id_segment(pinned) == Some(window.as_str()))
                    }
                    _ => identity.match_exec_alias.as_deref().is_some_and(|exec| {
                        (!exe_base.is_empty() && exec == exe_base)
                            || (!proc_name.is_empty() && exec == proc_name)
                    }),
                }
            });
            if found.is_some() {
                return found;
            }
        }
        None
    }
}

/// Case-, `-`/`_`/space-, and `.desktop`-suffix-insensitive form of an app id
/// (spaces appear in declared StartupWMClass values, never in real app ids).
fn normalize_id(id: &str) -> String {
    let id = id
        .trim()
        .to_ascii_lowercase()
        .replace(['_', ' '], "-");
    match id.strip_suffix(".desktop") {
        Some(stripped) if !stripped.is_empty() => stripped.to_string(),
        _ => id,
    }
}

/// Final reverse-DNS segment (`org.upscayl.upscayl` → `upscayl`), if any.
fn last_id_segment(id: &str) -> Option<&str> {
    let (_, segment) = id.rsplit_once('.')?;
    (segment.len() >= 2).then_some(segment)
}

impl CompiledPin {
    fn from_pin(
        pin: &Pin,
        identity: &impl Fn(&str) -> crate::apps::EntryIdentity,
    ) -> Option<Self> {
        if pin.kind != "app" {
            return None;
        }
        let mut implicit = None;
        let (mode, priority, rules) = match &pin.match_spec {
            Some(spec) if !spec.rules.is_empty() => (spec.mode, spec.priority, spec.rules.clone()),
            _ => {
                let app_id = pin.app_id()?;
                let hints = identity(app_id);
                let match_exec_alias = hints.match_exec_alias(app_id).map(str::to_string);
                let normalized = |value: Option<String>| {
                    value
                        .as_deref()
                        .map(normalize_id)
                        .filter(|value| !value.is_empty())
                };
                implicit = Some(ImplicitIdentity {
                    app_id: normalize_id(app_id),
                    wm_class: normalized(hints.wm_class),
                    match_exec_alias: normalized(match_exec_alias),
                });
                (
                    MatchMode::Any,
                    0,
                    vec![MatchRule {
                        field: MatchField::AppId,
                        op: MatchOp::Eq,
                        value: app_id.to_string(),
                    }],
                )
            }
        };
        let rules = rules.into_iter().map(CompiledRule::new).collect();
        Some(Self {
            id: pin.id.clone(),
            priority,
            mode,
            rules,
            implicit,
        })
    }

    fn matches(&self, task: &Task) -> bool {
        match self.mode {
            MatchMode::Any => self.rules.iter().any(|rule| rule.matches(task)),
            MatchMode::All => self.rules.iter().all(|rule| rule.matches(task)),
        }
    }
}

impl CompiledRule {
    fn new(rule: MatchRule) -> Self {
        let op = if rule.value.is_empty() {
            CompiledOp::Invalid
        } else {
            match rule.op {
                MatchOp::Eq => CompiledOp::Eq(rule.value),
                MatchOp::Contains => CompiledOp::Contains(rule.value),
                MatchOp::Regex => CompiledOp::Regex(Regex::new(&rule.value).ok()),
                MatchOp::Unknown => CompiledOp::Invalid,
            }
        };
        Self {
            field: rule.field,
            op,
        }
    }

    fn matches(&self, task: &Task) -> bool {
        match self.field {
            MatchField::AppId => self.matches_candidate(&task.app_id),
            MatchField::Title => self.matches_candidate(&task.title),
            MatchField::Pid => task
                .pid
                .map(|pid| self.matches_candidate(&pid.to_string()))
                .unwrap_or(false),
            MatchField::ResourceName => self.matches_candidate(&task.resource_name),
            MatchField::ProcessName => self.matches_candidate(&task.process.name),
            MatchField::Executable => self.matches_candidate(&task.process.executable),
            MatchField::Command => self.matches_candidate(&task.process.command),
            MatchField::Cgroup => self.matches_candidate(&task.process.cgroup),
            MatchField::Unknown => return false,
        }
    }

    fn matches_candidate(&self, candidate: &str) -> bool {
        match &self.op {
            CompiledOp::Eq(value) => candidate == value,
            CompiledOp::Contains(value) => candidate.contains(value),
            CompiledOp::Regex(Some(regex)) => regex.is_match(candidate),
            CompiledOp::Regex(None) | CompiledOp::Invalid => false,
        }
    }
}

pub fn normalize_presentation(
    name: Option<&str>,
    icon: Option<(&str, &str)>,
) -> Result<(Option<String>, Option<IconOverride>), String> {
    let name = name.map(str::trim).filter(|name| !name.is_empty());
    if name.is_some_and(|name| name.chars().count() > 256) {
        return Err("Display name is longer than 256 characters".to_string());
    }
    let icon = icon
        .map(|(src, value)| {
            let value = value.trim();
            if value.is_empty() {
                return Err("Icon value cannot be empty".to_string());
            }
            if value.len() > 16 * 1024 * 1024 {
                return Err("Icon value is too large".to_string());
            }
            Ok(IconOverride {
                src: IconSource::parse(src.trim())?,
                value: value.to_string(),
            })
        })
        .transpose()?;
    Ok((name.map(str::to_string), icon))
}

pub fn canonicalize_name_override(
    name: Option<String>,
    derived_name: Option<&str>,
) -> Option<String> {
    match (name, derived_name) {
        (Some(name), Some(derived)) if name == derived => None,
        (name, _) => name,
    }
}

pub fn normalize_match_spec(
    spec: Option<&MatchSpec>,
    default_app_id: Option<&str>,
) -> Result<Option<MatchSpec>, String> {
    let Some(spec) = spec else {
        return Ok(None);
    };
    if spec.rules.len() > 16 {
        return Err("A pin can have at most 16 match rules".to_string());
    }
    if !(1_000..=120_000).contains(&spec.launch_timeout_ms) {
        return Err("Launch timeout must be between 1000 and 120000 ms".to_string());
    }
    if !(-1_000..=1_000).contains(&spec.priority) {
        return Err("Match priority must be between -1000 and 1000".to_string());
    }
    let mut normalized = spec.clone();
    for rule in &mut normalized.rules {
        rule.value = rule.value.trim().to_string();
        if rule.value.is_empty() {
            return Err("Match rule values cannot be empty".to_string());
        }
        if rule.value.chars().count() > 1024 {
            return Err("Match rule values cannot exceed 1024 characters".to_string());
        }
        if matches!(rule.field, MatchField::Unknown) {
            return Err("Unsupported match field".to_string());
        }
        if matches!(rule.op, MatchOp::Unknown) {
            return Err("Unsupported match operator".to_string());
        }
        if matches!(rule.op, MatchOp::Regex) {
            Regex::new(&rule.value)
                .map_err(|error| format!("Invalid regular expression: {error}"))?;
        }
    }
    if normalized.rules.is_empty() || is_default_match_spec(&normalized, default_app_id) {
        return Ok(None);
    }
    Ok(Some(normalized))
}

/// Strip a live pin down to the machine-independent fields an exported preset
/// may carry. Absolute icon paths are intentionally omitted: sending a path
/// from the exporting machine would produce a broken override on the recipient.
/// Theme names and reasonably-sized inline data URLs are self-contained enough
/// to keep. The cumulative inline budget guarantees that a file exported by us
/// remains importable by us.
pub fn portable_pins(pins: &[Pin]) -> Vec<PortablePin> {
    let mut portable = Vec::new();
    let mut icon_bytes = 0;

    for pin in pins {
        if portable.len() == MAX_PORTABLE_PINS {
            break;
        }
        match pin.kind.as_str() {
            "separator" => portable.push(PortablePin {
                kind: "separator".into(),
                app_id: None,
                name: None,
                icon: None,
                match_spec: None,
            }),
            "app" => {
                let Some(app_id) = pin.app_id().map(str::trim) else {
                    continue;
                };
                if app_id.is_empty() {
                    continue;
                }
                let icon = portable_icon(pin.icon.as_ref(), Some(&mut icon_bytes));
                portable.push(PortablePin {
                    kind: "app".into(),
                    app_id: Some(app_id.to_string()),
                    name: pin.name.clone(),
                    icon,
                    match_spec: pin.match_spec.clone(),
                });
            }
            _ => {}
        }
    }

    portable
}

/// Return only icon overrides that can safely travel to another machine.
/// Import uses no cumulative budget because the complete file already passed
/// its 4 MiB size limit; export uses one to leave ample headroom within it.
fn portable_icon(
    icon: Option<&IconOverride>,
    icon_bytes: Option<&mut usize>,
) -> Option<IconOverride> {
    let icon = icon?;
    let value = icon.value.trim();
    if value.is_empty() {
        return None;
    }
    let source = match icon.src {
        IconSource::Theme if value.len() <= 16 * 1024 * 1024 => IconSource::Theme,
        IconSource::Dataurl if crate::apps::validate_data_url(value).is_ok() => {
            IconSource::Dataurl
        }
        _ => return None,
    };
    if let Some(used) = icon_bytes {
        let next = used.checked_add(value.len())?;
        if next > MAX_PORTABLE_ICON_BYTES {
            return None;
        }
        *used = next;
    }
    Some(IconOverride {
        src: source,
        value: value.to_string(),
    })
}

/// Validate a preset's portable pin payload against this machine. Missing
/// desktop entries and malformed match rules skip only their own pin; neither
/// can poison the current dock. Separators left dangling by skipped apps are
/// normalized away before the confirmation dialog sees the count.
pub fn prepare_portable_pins(
    source: &[PortablePin],
    mut desktop_exists: impl FnMut(&str) -> bool,
) -> PreparedPinImport {
    let mut pins = Vec::new();
    let mut unavailable = 0;
    let mut invalid = source.len().saturating_sub(MAX_PORTABLE_PINS);

    for portable in source.iter().take(MAX_PORTABLE_PINS) {
        if portable.kind == "separator" {
            pins.push(separator_pin());
            continue;
        }
        if portable.kind != "app" {
            invalid += 1;
            continue;
        }

        let Some(app_id) = portable
            .app_id
            .as_deref()
            .map(str::trim)
            .filter(|app_id| {
                !app_id.is_empty()
                    && app_id.chars().count() <= 255
                    && !app_id.chars().any(char::is_control)
            })
        else {
            invalid += 1;
            continue;
        };
        if !desktop_exists(app_id) {
            unavailable += 1;
            continue;
        }

        let match_spec = match normalize_match_spec(portable.match_spec.as_ref(), Some(app_id)) {
            Ok(spec) => spec,
            Err(_) => {
                invalid += 1;
                continue;
            }
        };
        let (name, _) = match normalize_presentation(portable.name.as_deref(), None) {
            Ok(presentation) => presentation,
            Err(_) => {
                invalid += 1;
                continue;
            }
        };
        // A bad presentation override should not discard an otherwise valid
        // launcher. It degrades to the desktop entry's own icon instead.
        let icon = portable_icon(portable.icon.as_ref(), None);
        let candidate = Pin {
            stack: None,
            id: gen_pin_id(),
            kind: "app".into(),
            source: PinSource {
                app_id: Some(app_id.to_string()),
                ..PinSource::default()
            },
            name,
            icon,
            match_spec,
        };
        if pins.iter().any(|pin| equivalent_pin(pin, &candidate)) {
            invalid += 1;
            continue;
        }
        pins.push(candidate);
    }
    normalize_separators(&mut pins);

    PreparedPinImport {
        pins,
        source_count: source.len(),
        unavailable,
        invalid,
    }
}

/// Apply already-validated imported pins. Merge preserves every existing pin
/// and its local presentation, appending only logical newcomers; Replace swaps
/// the list wholesale. Persistence and the frontend push stay with the caller
/// so the operation is one visible state transition.
pub fn apply_imported_pins(
    current: &mut Vec<Pin>,
    imported: &[Pin],
    mode: PinImportMode,
) -> PinImportResult {
    match mode {
        PinImportMode::Replace => {
            *current = imported.to_vec();
            PinImportResult {
                applied: current.len(),
                duplicates: 0,
            }
        }
        PinImportMode::Merge => {
            let mut additions = Vec::new();
            let mut duplicates = 0;
            for pin in imported {
                if pin.kind != "separator"
                    && (current.iter().any(|existing| equivalent_pin(existing, pin))
                        || additions
                            .iter()
                            .any(|existing| equivalent_pin(existing, pin)))
                {
                    duplicates += 1;
                    continue;
                }
                additions.push(pin.clone());
            }
            normalize_separators(&mut additions);
            let applied = additions.len();
            current.extend(additions);
            PinImportResult {
                applied,
                duplicates,
            }
        }
    }
}

fn equivalent_pin(left: &Pin, right: &Pin) -> bool {
    left.kind == right.kind
        && left.kind == "app"
        && left
            .app_id()
            .zip(right.app_id())
            .is_some_and(|(left, right)| normalize_id(left) == normalize_id(right))
        && left.match_spec == right.match_spec
}

fn normalize_separators(pins: &mut Vec<Pin>) {
    let mut previous_was_separator = true;
    pins.retain(|pin| {
        let separator = pin.kind == "separator";
        let keep = !separator || !previous_was_separator;
        previous_was_separator = separator;
        keep
    });
    if pins.last().is_some_and(|pin| pin.kind == "separator") {
        pins.pop();
    }
}

fn is_default_match_spec(spec: &MatchSpec, default_app_id: Option<&str>) -> bool {
    let Some(app_id) = default_app_id else {
        return false;
    };
    spec.rules.len() == 1
        && spec.rules[0].field == MatchField::AppId
        && spec.rules[0].op == MatchOp::Eq
        && spec.rules[0].value == app_id
        && spec.mode == MatchMode::Any
        && spec.priority == 0
        && spec.launch_timeout_ms == DEFAULT_LAUNCH_TIMEOUT_MS
}

pub fn app_pin(app_id: &str) -> Pin {
    Pin {
        stack: None,
        id: gen_pin_id(),
        kind: "app".to_string(),
        source: PinSource {
            app_id: Some(app_id.to_string()),
            ..PinSource::default()
        },
        name: None,
        icon: None,
        match_spec: None,
    }
}

pub fn folder_pin(path: &str) -> Pin {
    Pin {
        stack: None,
        id: gen_pin_id(),
        kind: "folder".to_string(),
        source: PinSource {
            path: Some(path.to_string()),
            ..PinSource::default()
        },
        name: None,
        icon: None,
        match_spec: None,
    }
}

pub fn separator_pin() -> Pin {
    Pin {
        stack: None,
        id: gen_pin_id(),
        kind: "separator".to_string(),
        source: PinSource::default(),
        name: None,
        icon: None,
        match_spec: None,
    }
}

/// Spec-less app pin naming the same launcher, tolerating the case / `-`/`_` /
/// `.desktop`-suffix drift between desktop-file ids and Wayland app_ids.
pub fn is_default_app_pin_for(pin: &Pin, app_id: &str) -> bool {
    pin.kind == "app"
        && pin.match_spec.is_none()
        && pin
            .app_id()
            .is_some_and(|pinned| normalize_id(pinned) == normalize_id(app_id))
}

fn decode_store(text: &str) -> Result<(Vec<Pin>, bool), String> {
    let current_error = match serde_json::from_str::<PinStore>(text) {
        Ok(store) => return Ok((store.pins, false)),
        Err(error) => error,
    };
    if let Ok(old) = serde_json::from_str::<Vec<String>>(text) {
        return Ok((old.iter().map(|app_id| app_pin(app_id)).collect(), true));
    }
    Err(format!("Could not parse pins file: {current_error}"))
}

/// Re-read the pin file without converting any read/parse failure into an
/// empty layout. Maintenance reloads use this checked path so a half-written or
/// malformed manual edit cannot erase the valid in-memory dock.
pub fn load_checked() -> Result<Vec<Pin>, String> {
    let path = path();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("Could not read {path:?}: {error}")),
    };
    decode_store(&text).map(|(pins, _legacy)| pins)
}

/// The pin file exists: pins were saved here before, even if none are left.
pub fn stored() -> bool {
    path().symlink_metadata().is_ok()
}

pub fn load() -> Vec<Pin> {
    let path = path();
    let error = match std::fs::read_to_string(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => error.to_string(),
        Ok(text) => match decode_store(&text) {
            Ok((pins, legacy)) => {
                if legacy {
                    save(&pins);
                }
                return pins;
            }
            Err(error) => error,
        },
    };
    eprintln!("[pins] {path:?} unreadable; starting without pins: {error}");
    let kept = set_aside(&path);
    crate::notify::background_error(
        "The Dock's pins couldn't be read",
        &unreadable_notice(&path, &error, kept.as_deref()),
    );
    Vec::new()
}

/// Move an unreadable pin store aside, beside it with the time in its name, so
/// the next save cannot overwrite what the user may still want back. Once
/// moved it is gone from the store's path, so later starts are quiet.
fn set_aside(path: &std::path::Path) -> Option<PathBuf> {
    let stamp = crate::xdg::local_time("%Y%m%d-%H%M%S", None)?;
    let backup = path.with_file_name(format!("pins.unreadable-{stamp}.json"));
    if backup.exists() {
        return None;
    }
    match std::fs::rename(path, &backup) {
        Ok(()) => Some(backup),
        Err(error) => {
            eprintln!("[pins] could not move {path:?} aside: {error}");
            None
        }
    }
}

fn unreadable_notice(
    path: &std::path::Path,
    error: &str,
    kept: Option<&std::path::Path>,
) -> String {
    let file = crate::display_path(path);
    match kept {
        Some(backup) => format!(
            "{file} could not be read ({error}). The Dock started without pins and kept the file \
             as {}; rename it back once it is fixed.",
            crate::display_path(backup)
        ),
        None => format!(
            "{file} could not be read ({error}), so the Dock started without pins. \
             Pinning anything now replaces that file."
        ),
    }
}

pub fn save(pins: &[Pin]) {
    if let Err(error) = save_checked(pins) {
        eprintln!("[pins] {error}");
        crate::notify::action_error("Couldn't save the Dock's pins", &error);
    }
}

/// Persist a complete pin list through a same-directory atomic rename. The
/// checked form lets destructive flows keep the current in-memory list intact
/// if the filesystem refuses the update.
pub fn save_checked(pins: &[Pin]) -> Result<(), String> {
    let path = path();
    let Some(dir) = path.parent() else {
        return Err("Pin storage path has no parent directory".to_string());
    };
    std::fs::create_dir_all(dir).map_err(|error| format!("Could not create pin storage: {error}"))?;
    let store = PinStore {
        version: PINS_VERSION,
        pins: pins.to_vec(),
    };
    let json = serde_json::to_string_pretty(&store)
        .map_err(|error| format!("Could not encode pins: {error}"))?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, json).map_err(|error| format!("Could not save pins: {error}"))?;
    std::fs::rename(&temporary, &path).map_err(|error| format!("Could not save pins: {error}"))
}

#[derive(serde::Serialize, serde::Deserialize)]
struct PinStore {
    version: u32,
    pins: Vec<Pin>,
}

fn default_pin_kind() -> String {
    "app".to_string()
}

fn default_launch_timeout_ms() -> u64 {
    DEFAULT_LAUNCH_TIMEOUT_MS
}

fn gen_pin_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("u{nanos:x}{counter:x}")
}

fn path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let config = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
    PathBuf::from(config).join("surfboard").join("pins.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unreadable_store_is_moved_aside_once() {
        let root =
            std::env::temp_dir().join(format!("surfboard-pins-aside-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let store = root.join("pins.json");
        std::fs::write(&store, "{\"version\": 2, \"pins\": [").unwrap();
        let backup = set_aside(&store).unwrap();
        assert!(!store.exists());
        assert_eq!(
            std::fs::read_to_string(&backup).unwrap(),
            "{\"version\": 2, \"pins\": ["
        );
        let name = backup.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("pins.unreadable-") && name.ends_with(".json"));
        // Nothing left to move: a later start finds no store at all.
        assert!(set_aside(&store).is_none());
        let notice = unreadable_notice(&store, "EOF while parsing", Some(&backup));
        assert!(notice.contains(name) && notice.contains("rename it back"));
        assert!(unreadable_notice(&store, "denied", None).contains("replaces that file"));
        std::fs::remove_dir_all(root).unwrap();
    }

    fn task(app_id: &str, title: &str) -> Task {
        Task {
            uuid: "window-1".to_string(),
            title: title.to_string(),
            app_id: app_id.to_string(),
            pid: Some(42),
            resource_name: String::new(),
            process: crate::process::Identity::default(),
            active: false,
            minimized: false,
            fullscreen_above_dock: false,
            state: 0,
            desktops: Vec::new(),
            activities: Vec::new(),
            geometry: crate::wl::WindowGeometry::default(),
        }
    }

    fn pin(id: &str, app_id: &str, match_spec: Option<MatchSpec>) -> Pin {
        Pin {
            stack: None,
            id: id.to_string(),
            kind: "app".to_string(),
            source: PinSource {
                app_id: Some(app_id.to_string()),
                ..PinSource::default()
            },
            name: None,
            icon: None,
            match_spec,
        }
    }

    fn rule(field: MatchField, op: MatchOp, value: &str) -> MatchRule {
        MatchRule {
            field,
            op,
            value: value.to_string(),
        }
    }

    #[test]
    fn old_typed_pins_load_without_new_fields() {
        let json = r#"{
          "version": 2,
          "pins": [{
            "id": "pin-1",
            "kind": "app",
            "source": { "app_id": "org.example.App" }
          }]
        }"#;
        let store: PinStore = serde_json::from_str(json).unwrap();
        assert!(store.pins[0].match_spec.is_none());
        assert_eq!(
            PinMatcher::new(&store.pins).matched_pin_id(&task("org.example.App", "")),
            Some("pin-1")
        );
    }

    #[test]
    fn checked_decode_rejects_malformed_content_instead_of_returning_empty() {
        assert!(decode_store(r#"{"version":2,"pins":["#).is_err());
    }

    #[test]
    fn checked_decode_accepts_current_and_legacy_pin_stores() {
        let current = r#"{
          "version": 2,
          "pins": [{
            "id": "pin-1",
            "kind": "app",
            "source": { "app_id": "org.example.App" }
          }]
        }"#;
        let (pins, legacy) = decode_store(current).unwrap();
        assert_eq!(pins[0].id, "pin-1");
        assert!(!legacy);

        let (pins, legacy) = decode_store(r#"["org.example.Legacy"]"#).unwrap();
        assert_eq!(pins[0].app_id(), Some("org.example.Legacy"));
        assert!(legacy);
    }

    #[test]
    fn explicit_rules_support_contains_regex_and_all_mode() {
        let spec = MatchSpec {
            rules: vec![
                rule(MatchField::AppId, MatchOp::Eq, "org.wezfurlong.wezterm"),
                rule(MatchField::Title, MatchOp::Regex, r"\bVim\b"),
            ],
            mode: MatchMode::All,
            priority: 0,
            launch_timeout_ms: 8_000,
        };
        let pins = [pin("vim", "org.vim.Vim", Some(spec))];
        let matcher = PinMatcher::new(&pins);
        assert_eq!(
            matcher.matched_pin_id(&task("org.wezfurlong.wezterm", "README - Vim")),
            Some("vim")
        );
        assert_eq!(
            matcher.matched_pin_id(&task("org.wezfurlong.wezterm", "Shell")),
            None
        );
    }

    #[test]
    fn priority_wins_independently_of_pin_order() {
        let spec = |priority| MatchSpec {
            rules: vec![rule(MatchField::Title, MatchOp::Contains, "Project")],
            mode: MatchMode::Any,
            priority,
            launch_timeout_ms: DEFAULT_LAUNCH_TIMEOUT_MS,
        };
        let pins = [
            pin("low", "first.app", Some(spec(0))),
            pin("high", "second.app", Some(spec(10))),
        ];
        assert_eq!(
            PinMatcher::new(&pins).matched_pin_id(&task("host.app", "Project")),
            Some("high")
        );
    }

    #[test]
    fn invalid_regex_never_matches() {
        let spec = MatchSpec {
            rules: vec![rule(MatchField::Title, MatchOp::Regex, "(")],
            mode: MatchMode::Any,
            priority: 0,
            launch_timeout_ms: DEFAULT_LAUNCH_TIMEOUT_MS,
        };
        let pins = [pin("bad", "bad.app", Some(spec))];
        assert_eq!(
            PinMatcher::new(&pins).matched_pin_id(&task("bad.app", "anything")),
            None
        );
    }

    #[test]
    fn process_identity_fields_are_matchable() {
        let spec = MatchSpec {
            rules: vec![
                rule(MatchField::Pid, MatchOp::Eq, "42"),
                rule(MatchField::ProcessName, MatchOp::Eq, "ghostty"),
                rule(MatchField::Executable, MatchOp::Contains, "/bin/ghostty"),
                rule(MatchField::Cgroup, MatchOp::Contains, "ghostty.scope"),
            ],
            mode: MatchMode::All,
            priority: 0,
            launch_timeout_ms: DEFAULT_LAUNCH_TIMEOUT_MS,
        };
        let pins = [pin("terminal", "ghostty", Some(spec))];
        let mut task = task("host.app", "Terminal");
        task.process.name = "ghostty".to_string();
        task.process.executable = "/usr/bin/ghostty".to_string();
        task.process.cgroup = "/app.slice/ghostty.scope".to_string();
        assert_eq!(
            PinMatcher::new(&pins).matched_pin_id(&task),
            Some("terminal")
        );
    }

    #[test]
    fn process_field_names_deserialize_from_pin_json() {
        for field in [
            "pid",
            "resource_name",
            "process_name",
            "executable",
            "command",
            "cgroup",
        ] {
            let json = format!(r#"{{"field":"{field}","op":"contains","value":"x"}}"#);
            let rule: MatchRule = serde_json::from_str(&json).unwrap();
            assert!(!matches!(rule.field, MatchField::Unknown));
        }
    }

    #[test]
    fn launch_timeout_is_bounded() {
        let mut pin = pin("app", "app", None);
        assert_eq!(pin.launch_timeout_ms(), DEFAULT_LAUNCH_TIMEOUT_MS);
        pin.match_spec = Some(MatchSpec {
            rules: Vec::new(),
            mode: MatchMode::Any,
            priority: 0,
            launch_timeout_ms: 0,
        });
        assert_eq!(pin.launch_timeout_ms(), 1_000);
    }

    #[test]
    fn match_spec_is_trimmed_and_validated() {
        let spec = MatchSpec {
            rules: vec![rule(MatchField::Title, MatchOp::Regex, r"  \bVim\b  ")],
            mode: MatchMode::All,
            priority: 10,
            launch_timeout_ms: 8_000,
        };
        let normalized = normalize_match_spec(Some(&spec), Some("org.vim.Vim"))
            .unwrap()
            .unwrap();
        assert_eq!(normalized.rules[0].value, r"\bVim\b");

        let invalid = MatchSpec {
            rules: vec![rule(MatchField::Title, MatchOp::Regex, "(")],
            ..spec
        };
        assert!(normalize_match_spec(Some(&invalid), Some("org.vim.Vim")).is_err());
    }

    #[test]
    fn default_match_spec_is_not_stored_as_an_override() {
        let spec = MatchSpec {
            rules: vec![rule(MatchField::AppId, MatchOp::Eq, "org.example.App")],
            mode: MatchMode::Any,
            priority: 0,
            launch_timeout_ms: DEFAULT_LAUNCH_TIMEOUT_MS,
        };
        assert!(normalize_match_spec(Some(&spec), Some("org.example.App"))
            .unwrap()
            .is_none());
        assert!(normalize_match_spec(None, Some("org.example.App"))
            .unwrap()
            .is_none());
    }

    /// Hermetic matcher: identity hints fixed to empty so tests never read
    /// desktop files installed on the dev machine.
    fn matcher(pins: &[Pin]) -> PinMatcher {
        PinMatcher::with_identity(pins, |_| Default::default())
    }

    #[test]
    fn fallback_bridges_desktop_ids_to_wayland_app_ids() {
        let pins = vec![
            pin("telegram", "org.telegram", None),
            pin("ytmusic", "youtube-music", None),
            pin("upscayl", "org.upscayl.Upscayl", None),
        ];
        let matcher = matcher(&pins);

        assert_eq!(
            matcher.matched_pin_id(&task("org.telegram.desktop", "")),
            Some("telegram")
        );

        let mut electron = task("com.github.th_ch.youtube_music", "");
        electron.resource_name = "youtube-music".to_string();
        assert_eq!(matcher.matched_pin_id(&electron), Some("ytmusic"));

        assert_eq!(matcher.matched_pin_id(&task("Upscayl", "")), Some("upscayl"));
        assert_eq!(matcher.matched_pin_id(&task("org.gnome.Nautilus", "")), None);
    }

    #[test]
    fn exact_app_id_match_wins_over_any_fallback_bridge() {
        // "a" sorts first and would bridge via suffix-strip, but "b" holds an
        // exact implicit rule — the exact pass must win before fallback runs.
        let pins = vec![
            pin("a", "org.telegram", None),
            pin("b", "org.telegram.desktop", None),
        ];
        assert_eq!(
            matcher(&pins).matched_pin_id(&task("org.telegram.desktop", "")),
            Some("b")
        );
    }

    #[test]
    fn wm_class_and_exec_tiers_bridge_declared_identities() {
        let identity = |app_id: &str| match app_id {
            "signal-desktop" => crate::apps::EntryIdentity {
                wm_class: Some("Signal".to_string()),
                exec_base: None,
                alias_for: None,
            },
            "com.vendor.OpaqueId" => crate::apps::EntryIdentity {
                wm_class: None,
                exec_base: Some("myapp".to_string()),
                alias_for: None,
            },
            _ => Default::default(),
        };
        let pins = vec![
            pin("signal", "signal-desktop", None),
            pin("opaque", "com.vendor.OpaqueId", None),
        ];
        let matcher = PinMatcher::with_identity(&pins, identity);

        // StartupWMClass declared by the entry matches the live app_id.
        assert_eq!(matcher.matched_pin_id(&task("signal", "")), Some("signal"));

        // Exec argv0 matches the window's process when every id-shaped tier
        // misses ("wrong.Thing" shares no segment with the pin ids).
        let mut by_exec = task("wrong.Thing", "");
        by_exec.process.executable = "/usr/bin/myapp".to_string();
        assert_eq!(matcher.matched_pin_id(&by_exec), Some("opaque"));

        // Same process shape but no exec hint on file -> no match.
        let mut unhinted = task("wrong.Thing", "");
        unhinted.process.executable = "/usr/bin/other".to_string();
        assert_eq!(matcher.matched_pin_id(&unhinted), None);
    }

    #[test]
    fn shared_brave_executable_never_steals_generic_browser_windows() {
        let linear_id = "brave-bgdbmehlmdmddlgneophbcddadgknlpm-Default";
        let spotify_id = "Spotify";
        let identity = |app_id: &str| match app_id {
            "brave-origin" => crate::apps::EntryIdentity {
                wm_class: Some("brave-origin".to_string()),
                exec_base: Some("brave-origin".to_string()),
                alias_for: None,
            },
            id if id == linear_id => crate::apps::EntryIdentity {
                wm_class: Some("crx_bgdbmehlmdmddlgneophbcddadgknlpm".to_string()),
                exec_base: Some("brave".to_string()),
                alias_for: None,
            },
            "Spotify" => crate::apps::EntryIdentity {
                wm_class: Some("crx_pjibgclleladliembfgfagdaldikeohf".to_string()),
                exec_base: Some("brave".to_string()),
                alias_for: None,
            },
            _ => Default::default(),
        };
        let pins = vec![
            pin("origin", "brave-origin", None),
            pin("linear", linear_id, None),
            pin("spotify", spotify_id, None),
        ];
        let matcher = PinMatcher::with_identity(&pins, identity);

        let mut generic = task("brave-browser", "New Tab - Brave");
        generic.resource_name = "brave-browser".to_string();
        generic.process.name = "brave".to_string();
        generic.process.executable = "/opt/brave-bin/brave".to_string();
        assert_eq!(matcher.matched_pin_id(&generic), None);

        assert_eq!(
            matcher.matched_pin_id(&task("brave-origin", "Brave Origin")),
            Some("origin")
        );
        assert_eq!(
            matcher.matched_pin_id(&task(
                "crx_bgdbmehlmdmddlgneophbcddadgknlpm",
                "Linear"
            )),
            Some("linear")
        );
        assert_eq!(
            matcher.matched_pin_id(&task(
                "crx_pjibgclleladliembfgfagdaldikeohf",
                "Spotify"
            )),
            Some("spotify")
        );
    }

    #[test]
    fn delegated_kcm_launchers_never_claim_the_shared_system_settings_window() {
        let identity = |app_id: &str| match app_id {
            "kcm_bluetooth" | "kcm_networkmanagement" => crate::apps::EntryIdentity {
                wm_class: None,
                exec_base: Some("systemsettings".to_string()),
                alias_for: Some("systemsettings".to_string()),
            },
            _ => Default::default(),
        };
        let pins = vec![
            pin("bluetooth", "kcm_bluetooth", None),
            pin("network", "kcm_networkmanagement", None),
        ];
        let matcher = PinMatcher::with_identity(&pins, identity);
        let mut settings = task("systemsettings", "Bluetooth — System Settings");
        settings.process.name = "systemsettings".to_string();
        settings.process.executable = "/usr/bin/systemsettings".to_string();

        assert_eq!(matcher.matched_pin_id(&settings), None);
    }

    #[test]
    fn custom_spec_pins_never_join_the_fallback_bridge() {
        let spec = MatchSpec {
            rules: vec![rule(MatchField::Title, MatchOp::Contains, "Editor")],
            mode: MatchMode::Any,
            priority: 0,
            launch_timeout_ms: DEFAULT_LAUNCH_TIMEOUT_MS,
        };
        let pins = vec![pin("custom", "org.telegram", Some(spec))];
        assert_eq!(
            matcher(&pins).matched_pin_id(&task("org.telegram.desktop", "")),
            None
        );
    }

    #[test]
    fn default_app_pin_check_tolerates_id_drift() {
        let p = pin("a", "org.telegram", None);
        assert!(is_default_app_pin_for(&p, "org.telegram.desktop"));
        assert!(is_default_app_pin_for(&p, "Org.Telegram"));
        assert!(!is_default_app_pin_for(&p, "org.telegram2"));
    }

    #[test]
    fn only_spec_less_app_pins_are_default_app_pins() {
        assert!(is_default_app_pin_for(&pin("plain", "app", None), "app"));
        let spec = MatchSpec {
            rules: vec![rule(MatchField::Title, MatchOp::Contains, "Vim")],
            mode: MatchMode::Any,
            priority: 0,
            launch_timeout_ms: DEFAULT_LAUNCH_TIMEOUT_MS,
        };
        assert!(!is_default_app_pin_for(
            &pin("matched", "app", Some(spec)),
            "app"
        ));
        assert!(!is_default_app_pin_for(&separator_pin(), "app"));
    }

    #[test]
    fn match_spec_limits_are_enforced() {
        let spec = MatchSpec {
            rules: vec![rule(MatchField::Title, MatchOp::Contains, "x"); 17],
            mode: MatchMode::Any,
            priority: 0,
            launch_timeout_ms: DEFAULT_LAUNCH_TIMEOUT_MS,
        };
        assert!(normalize_match_spec(Some(&spec), Some("app")).is_err());

        let out_of_range = MatchSpec {
            rules: vec![rule(MatchField::Title, MatchOp::Contains, "x")],
            mode: MatchMode::Any,
            priority: 1_001,
            launch_timeout_ms: 999,
        };
        assert!(normalize_match_spec(Some(&out_of_range), Some("app")).is_err());
    }

    #[test]
    fn presentation_is_normalized() {
        let (name, icon) = normalize_presentation(
            Some("  Terminal  "),
            Some(("theme", " utilities-terminal ")),
        )
        .unwrap();
        assert_eq!(name.as_deref(), Some("Terminal"));
        assert!(matches!(
            icon.as_ref().map(|icon| icon.src),
            Some(IconSource::Theme)
        ));
        assert_eq!(icon.unwrap().value, "utilities-terminal");
    }

    #[test]
    fn derived_name_is_not_stored_as_an_override() {
        assert_eq!(
            canonicalize_name_override(Some("Kitty".to_string()), Some("Kitty")),
            None
        );
        assert_eq!(
            canonicalize_name_override(Some("kitty".to_string()), Some("Kitty")),
            Some("kitty".to_string())
        );
    }

    #[test]
    fn unknown_icon_sources_do_not_invalidate_store() {
        let json = r#"{
          "version": 2,
          "pins": [{
            "id": "pin-1",
            "kind": "app",
            "source": { "app_id": "org.example.App" },
            "icon": { "src": "future-source", "value": "anything" }
          }]
        }"#;
        let store: PinStore = serde_json::from_str(json).unwrap();
        assert!(matches!(
            store.pins[0].icon.as_ref().map(|icon| icon.src),
            Some(IconSource::Unknown)
        ));
    }

    #[test]
    fn portable_export_omits_runtime_ids_and_local_icon_paths() {
        let mut local = pin("machine-id", "org.example.Local", None);
        local.name = Some("My Local App".into());
        local.icon = Some(IconOverride {
            src: IconSource::Path,
            value: "/home/me/icon.png".into(),
        });
        let mut themed = pin("another-id", "org.example.Theme", None);
        themed.icon = Some(IconOverride {
            src: IconSource::Theme,
            value: "example-theme-icon".into(),
        });

        let portable = portable_pins(&[local, separator_pin(), themed]);
        let json = serde_json::to_string(&portable).unwrap();

        assert_eq!(portable.len(), 3);
        assert_eq!(portable[0].name.as_deref(), Some("My Local App"));
        assert!(portable[0].icon.is_none());
        assert!(matches!(
            portable[2].icon.as_ref().map(|icon| icon.src),
            Some(IconSource::Theme)
        ));
        assert!(!json.contains("machine-id"));
        assert!(!json.contains("/home/me"));
    }

    #[test]
    fn portable_export_caps_inline_icon_payload() {
        let mut first = pin("first", "org.example.First", None);
        first.icon = Some(IconOverride {
            src: IconSource::Dataurl,
            value: format!(
                "data:image/png,{}",
                "a".repeat(MAX_PORTABLE_ICON_BYTES - 32)
            ),
        });
        let mut overflow = pin("overflow", "org.example.Overflow", None);
        overflow.icon = Some(IconOverride {
            src: IconSource::Dataurl,
            value: "data:image/png,too-much-after-the-first-icon".into(),
        });

        let portable = portable_pins(&[first, overflow]);

        assert!(portable[0].icon.is_some());
        assert!(portable[1].icon.is_none());
    }

    #[test]
    fn portable_import_skips_unavailable_apps_and_invalid_rules() {
        let valid = PortablePin {
            kind: "app".into(),
            app_id: Some("org.example.Valid".into()),
            name: Some("  Valid  ".into()),
            icon: Some(IconOverride {
                src: IconSource::Dataurl,
                value: "data:text/html,<script></script>".into(),
            }),
            match_spec: None,
        };
        let mut unavailable = valid.clone();
        unavailable.app_id = Some("org.example.Missing".into());
        let mut invalid = valid.clone();
        invalid.app_id = Some("org.example.Invalid".into());
        invalid.match_spec = Some(MatchSpec {
            rules: vec![rule(MatchField::Title, MatchOp::Regex, "(")],
            mode: MatchMode::Any,
            priority: 0,
            launch_timeout_ms: DEFAULT_LAUNCH_TIMEOUT_MS,
        });
        let separator = PortablePin {
            kind: "separator".into(),
            app_id: None,
            name: None,
            icon: None,
            match_spec: None,
        };

        let prepared = prepare_portable_pins(
            &[separator.clone(), unavailable, separator.clone(), invalid, separator, valid],
            |app_id| app_id != "org.example.Missing",
        );

        assert_eq!(prepared.source_count, 6);
        assert_eq!(prepared.unavailable, 1);
        assert_eq!(prepared.invalid, 1);
        assert_eq!(prepared.pins.len(), 1, "dangling separators are removed");
        assert_eq!(prepared.pins[0].app_id(), Some("org.example.Valid"));
        assert_eq!(prepared.pins[0].name.as_deref(), Some("Valid"));
        assert!(prepared.pins[0].icon.is_none());
    }

    #[test]
    fn merge_preserves_local_pins_while_replace_uses_the_imported_order() {
        let mut local = pin("local-alpha", "org.example.Alpha", None);
        local.name = Some("My Alpha".into());
        let imported = vec![
            pin("import-alpha", "org.example.Alpha", None),
            separator_pin(),
            pin("import-beta", "org.example.Beta", None),
        ];

        let mut merged = vec![local];
        let result = apply_imported_pins(&mut merged, &imported, PinImportMode::Merge);
        assert_eq!(result, PinImportResult { applied: 1, duplicates: 1 });
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].name.as_deref(), Some("My Alpha"));
        assert_eq!(merged[1].app_id(), Some("org.example.Beta"));

        let result = apply_imported_pins(&mut merged, &imported, PinImportMode::Replace);
        assert_eq!(result, PinImportResult { applied: 3, duplicates: 0 });
        assert_eq!(merged[0].id, "import-alpha");
        assert_eq!(merged[1].kind, "separator");
        assert_eq!(merged[2].id, "import-beta");
    }
}
