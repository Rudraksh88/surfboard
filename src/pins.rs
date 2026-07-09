use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;

use crate::wl::Task;

const PINS_VERSION: u32 = 2;
pub const DEFAULT_LAUNCH_TIMEOUT_MS: u64 = 15_000;

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Pin {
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

impl Pin {
    pub fn app_id(&self) -> Option<&str> {
        self.source.app_id.as_deref()
    }

    pub fn launch_timeout_ms(&self) -> u64 {
        self.match_spec
            .as_ref()
            .map(|spec| spec.launch_timeout_ms)
            .unwrap_or(DEFAULT_LAUNCH_TIMEOUT_MS)
            .clamp(1_000, 120_000)
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Eq)]
pub struct IconOverride {
    #[serde(default)]
    pub src: IconSource,
    #[serde(default)]
    pub value: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Default, PartialEq, Eq)]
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
    pub app_id: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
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

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct MatchRule {
    #[serde(default)]
    pub field: MatchField,
    #[serde(default)]
    pub op: MatchOp,
    #[serde(default)]
    pub value: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Default)]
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

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "lowercase")]
pub enum MatchOp {
    #[default]
    Eq,
    Contains,
    Regex,
    #[serde(other)]
    Unknown,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "lowercase")]
pub enum MatchMode {
    #[default]
    Any,
    All,
}

#[derive(serde::Serialize)]
pub struct PinDto {
    pub id: String,
    pub kind: String,
    pub app_id: Option<String>,
    pub name: String,
    pub icon: Option<String>,
    pub name_override: Option<String>,
    pub icon_override: Option<IconOverride>,
    pub icon_error: Option<String>,
    pub match_spec: Option<MatchSpec>,
    pub launch_timeout_ms: u64,
}

#[derive(serde::Serialize)]
pub struct TaskDto<'a> {
    pub uuid: &'a str,
    pub title: &'a str,
    pub app_id: &'a str,
    pub active: bool,
    pub minimized: bool,
    pub matched_pin_id: Option<&'a str>,
}

impl<'a> TaskDto<'a> {
    pub fn new(task: &'a Task, matcher: &'a PinMatcher) -> Self {
        Self {
            uuid: &task.uuid,
            title: &task.title,
            app_id: &task.app_id,
            active: task.active,
            minimized: task.minimized,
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
        let mut pins: Vec<CompiledPin> = pins.iter().filter_map(CompiledPin::from_pin).collect();
        pins.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
        Self { pins }
    }

    pub fn matched_pin_id<'a>(&'a self, task: &Task) -> Option<&'a str> {
        self.pins
            .iter()
            .find(|pin| pin.matches(task))
            .map(|pin| pin.id.as_str())
    }
}

impl CompiledPin {
    fn from_pin(pin: &Pin) -> Option<Self> {
        if pin.kind == "separator" {
            return None;
        }
        let (mode, priority, rules) = match &pin.match_spec {
            Some(spec) if !spec.rules.is_empty() => (spec.mode, spec.priority, spec.rules.clone()),
            _ => {
                let app_id = pin.app_id()?;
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

pub fn app_pin(app_id: &str) -> Pin {
    Pin {
        id: gen_pin_id(),
        kind: "app".to_string(),
        source: PinSource {
            app_id: Some(app_id.to_string()),
        },
        name: None,
        icon: None,
        match_spec: None,
    }
}

pub fn separator_pin() -> Pin {
    Pin {
        id: gen_pin_id(),
        kind: "separator".to_string(),
        source: PinSource::default(),
        name: None,
        icon: None,
        match_spec: None,
    }
}

pub fn pin_has_app_id(pin: &Pin, app_id: &str) -> bool {
    pin.app_id() == Some(app_id)
}

pub fn load() -> Vec<Pin> {
    let Ok(text) = std::fs::read_to_string(path()) else {
        return Vec::new();
    };
    if let Ok(store) = serde_json::from_str::<PinStore>(&text) {
        return store.pins;
    }
    if let Ok(old) = serde_json::from_str::<Vec<String>>(&text) {
        let pins: Vec<Pin> = old.iter().map(|app_id| app_pin(app_id)).collect();
        save(&pins);
        return pins;
    }
    eprintln!("[pins] {:?} unparseable; ignoring", path());
    Vec::new()
}

pub fn save(pins: &[Pin]) {
    let path = path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let store = PinStore {
        version: PINS_VERSION,
        pins: pins.to_vec(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&store) {
        let _ = std::fs::write(path, json);
    }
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
    PathBuf::from(config).join("svelte-dock").join("pins.json")
}

#[cfg(test)]
mod tests {
    use super::*;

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
        }
    }

    fn pin(id: &str, app_id: &str, match_spec: Option<MatchSpec>) -> Pin {
        Pin {
            id: id.to_string(),
            kind: "app".to_string(),
            source: PinSource {
                app_id: Some(app_id.to_string()),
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
}
