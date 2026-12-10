//! The folder stacks runtime: which Quickshell, QML, native module and folder
//! adapter run a stack, checked before anything starts, and how they start.
//! The dock runs it resident (hosted); `surfboard --stacks` runs it for tools
//! and tests, standalone or hosted. One complete set is chosen from the
//! running binary, never from the checkout used to compile it: a development
//! binary fails locally instead of opening an installed UI.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// jemalloc settings for the Quickshells (Quickshell links jemalloc, which
/// by default keeps 4 arenas per CPU, 80 here, and purges an idle arena's
/// freed pages only when that arena allocates again). Measured in the rig
/// (PSS): the dock surface 184 → 90 MiB, the stacks helper 77 → 51 MiB idle
/// and 267 → 160 MiB with a Grid open, with unchanged frame timing and stack
/// open latency (docs/qml-dock-port.md, "Memory follow-up").
pub const MALLOC_CONF: &str = "background_thread:true,narenas:2,dirty_decay_ms:1000,muzzy_decay_ms:1000";

/// The process names the Quickshells run under (see `quickshell_command`).
pub const STACKS_PROCESS: &str = "surfboard-stacks";
pub const DOCK_PROCESS: &str = "surfboard-dock";
pub const SETTINGS_PROCESS: &str = "surfboard-settings";

#[derive(Debug, PartialEq)]
pub struct Runtime {
    pub quickshell: PathBuf,
    pub imports: PathBuf,
    pub backend: PathBuf,
    pub ui: PathBuf,
}

/// The stacks files for the binary at `executable`: its checkout's `stacks/`
/// when it runs from that checkout's `target/`, else `lib/surfboard/stacks`
/// under its installation prefix (DESTDIR staging trees included). True for
/// a checkout.
pub fn root_for(executable: &Path) -> (PathBuf, bool) {
    for ancestor in executable.ancestors().skip(1) {
        if ancestor.file_name().is_some_and(|name| name == "target") {
            if let Some(repo) = ancestor.parent().filter(|repo| repo.join("Cargo.toml").is_file()) {
                return (repo.join("stacks"), true);
            }
        }
    }
    let prefix = executable.parent().and_then(Path::parent).unwrap_or(Path::new("/usr"));
    (prefix.join("lib/surfboard/stacks"), false)
}

pub(crate) fn executable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// `shutil.which`: a command with a slash as given, else the first
/// executable of that name on `path`.
pub(crate) fn which(command: &OsStr, path: Option<&OsStr>) -> Option<PathBuf> {
    if command.as_encoded_bytes().contains(&b'/') {
        let candidate = PathBuf::from(command);
        return executable(&candidate).then_some(candidate);
    }
    let path = path.unwrap_or(OsStr::new("/usr/local/bin:/usr/bin:/bin"));
    std::env::split_paths(path).map(|dir| dir.join(command)).find(|candidate| executable(candidate))
}

fn absolute(path: PathBuf) -> PathBuf {
    if path.is_absolute() {
        path
    } else {
        std::env::current_dir().map(|cwd| cwd.join(&path)).unwrap_or(path)
    }
}

/// Resolve one complete runtime for the binary at `executable`, reading the
/// environment through `env`. `SURFBOARD_QUICKSHELL` names another
/// Quickshell (its Qt compatibility is the caller's), `SURFBOARD_STACK_BACKEND`
/// another folder adapter.
pub fn resolve(executable_path: &Path, env: &dyn Fn(&str) -> Option<OsString>) -> Result<Runtime, String> {
    let (root, development) = root_for(executable_path);
    let imports = if development { root.parent().unwrap_or(&root).join("build/stacks-native") } else { root.join("qml") };
    let command = env("SURFBOARD_QUICKSHELL").filter(|c| !c.is_empty()).unwrap_or_else(|| "quickshell".into());
    let quickshell = match which(&command, env("PATH").as_deref()) {
        Some(found) => absolute(found),
        None if !command.as_encoded_bytes().contains(&b'/') => {
            return Err("Quickshell is not installed; install the quickshell package".into());
        }
        None => absolute(PathBuf::from(&command)),
    };
    // The adapter is a sibling helper: next to a checkout's binary, in the
    // libexec directory of a package.
    let backend = match env("SURFBOARD_STACK_BACKEND").filter(|b| !b.is_empty()) {
        Some(backend) => PathBuf::from(backend),
        None if development => executable_path.with_file_name("surfboard-stack-folder"),
        None => root.parent().unwrap_or(&root).join("surfboard-stack-folder"),
    };
    let module = imports.join("Surfboard/Stacks/Native");
    let native = if development { imports.join("libstacks-native.so") } else { module.join("libstacks-native.so") };
    let runtime = Runtime { quickshell, imports, backend, ui: root.join("ui/shell.qml") };
    let required = [
        &runtime.quickshell,
        &runtime.backend,
        &runtime.ui,
        &module.join("qmldir"),
        &module.join("libstacks-nativeplugin.so"),
        &native,
    ];
    if let Some(missing) = required.iter().find(|path| !path.is_file()) {
        return Err(format!("Stacks runtime is incomplete: missing {}", missing.display()));
    }
    for program in [&runtime.quickshell, &runtime.backend] {
        if !executable(program) {
            return Err(format!("Stacks runtime is not executable: {}", program.display()));
        }
    }
    if !development {
        let mut library_dirs: Vec<PathBuf> = env("LD_LIBRARY_PATH")
            .map(|dirs| std::env::split_paths(&dirs).filter(|d| !d.as_os_str().is_empty()).collect())
            .unwrap_or_default();
        library_dirs.extend(system_library_dirs());
        check_qt(&root.join("qt-versions.json"), &library_dirs)?;
    }
    Ok(runtime)
}

/// Where distributions keep their libraries: Arch's /usr/lib, Fedora's and
/// openSUSE's /usr/lib64, Debian's and Ubuntu's multiarch directory.
fn system_library_dirs() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/usr/lib"),
        PathBuf::from("/usr/lib64"),
        PathBuf::from(format!("/usr/lib/{}-linux-gnu", std::env::consts::ARCH)),
    ]
}

/// The native module needs at least the Qt it was built with, which the
/// package records in `qt-versions.json`. Its Qt symbols are public and
/// versioned per minor release, and Qt keeps them working in every later Qt 6;
/// it imports no private ones (the private-qt-symbols ctest), so a newer Qt
/// passes. An older one, after a partial upgrade or a downgrade, would not load
/// it.
pub fn check_qt(manifest: &Path, library_dirs: &[PathBuf]) -> Result<(), String> {
    let Ok(text) = std::fs::read_to_string(manifest) else {
        return Ok(());
    };
    let name = manifest.file_name().unwrap_or_default().to_string_lossy();
    let built: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text)
        .map_err(|error| format!("Stacks runtime has an unreadable {name}: {error}"))?;
    for (library, version) in built {
        let version = match version {
            serde_json::Value::String(text) => text,
            other => other.to_string(),
        };
        if let Some(found) = installed_qt(&library, library_dirs) {
            if older(&found, &version) {
                return Err(format!(
                    "Surfboard was built with Qt {version}, and the installed Qt {found} is older: update Qt or rebuild surfboard."
                ));
            }
        }
    }
    Ok(())
}

/// Whether dotted version `a` is older than `b`, by number ("6.9.0" is older
/// than "6.11.1"); false when either does not parse.
fn older(a: &str, b: &str) -> bool {
    let parse = |v: &str| v.split('.').map(|n| n.parse::<u64>().ok()).collect::<Option<Vec<_>>>();
    match (parse(a), parse(b)) {
        (Some(a), Some(b)) => a < b,
        _ => false,
    }
}

/// The version suffix of the file the loader would pick for `library`, e.g.
/// `libQt6Core.so.6.11.1`; None when it is missing or unversioned.
pub fn installed_qt(library: &str, library_dirs: &[PathBuf]) -> Option<String> {
    let path = library_dirs.iter().map(|dir| dir.join(format!("lib{library}.so.6"))).find(|p| p.exists())?;
    let name = std::fs::canonicalize(&path).ok()?.file_name()?.to_string_lossy().into_owned();
    let version = name.strip_prefix(&format!("lib{library}.so."))?;
    (version.matches('.').count() >= 2).then(|| version.to_string())
}

/// Where the stacks UI keeps small state across runs (the Grid subtitle mode).
/// Empty when the directory cannot be created: nothing is saved.
fn state_file() -> OsString {
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/state"))
        .join("surfboard");
    match std::fs::create_dir_all(&base) {
        Ok(()) => base.join("stacks.json").into_os_string(),
        Err(_) => OsString::new(),
    }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into()))
}

/// One launch: hosted (the dock's resident helper, driven over stdin) or a
/// standalone stack on one folder.
#[derive(Debug, PartialEq)]
pub struct Launch {
    pub host: bool,
    pub folder: PathBuf,
    pub grid: bool,
    pub limit: Option<u32>,
    pub sort: crate::stack_settings::Sort,
    pub pin_x: f64,
    pub bottom: u32,
    pub cache: Option<PathBuf>,
    pub capture: Option<PathBuf>,
    pub timeout: u32,
}

impl Launch {
    pub fn host() -> Self {
        Launch {
            host: true,
            folder: home().join("Downloads"),
            grid: false,
            limit: None,
            sort: Default::default(),
            pin_x: -1.0,
            bottom: 90,
            cache: None,
            capture: None,
            timeout: 0,
        }
    }
}

/// Quickshell on the stacks UI with this launch's environment. A standalone
/// launch wears the dock's saved style; hosted, the dock sends it with the
/// first opening.
pub fn command(runtime: &Runtime, launch: &Launch) -> Command {
    let mut command = quickshell_command(&runtime.quickshell, STACKS_PROCESS);
    command.arg("--path").arg(&runtime.ui);
    if launch.host {
        command.env("SURFBOARD_STACK_HOST", "1");
    }
    let mut imports = runtime.imports.clone().into_os_string();
    if let Some(existing) = std::env::var_os("QML_IMPORT_PATH").filter(|p| !p.is_empty()) {
        imports.push(":");
        imports.push(existing);
    }
    command.env("QML_IMPORT_PATH", imports).env("QS_APP_ID", "surfboard-stacks");
    if std::env::var_os("SURFBOARD_STACK_STATE").is_none_or(|s| s.is_empty()) {
        command.env("SURFBOARD_STACK_STATE", state_file());
    }
    if !launch.host {
        // Read-only, as launch.py was: a tool must not migrate or rewrite the
        // dock's settings.
        let style = crate::stack_style::style(&crate::config::read());
        for (name, key) in [("tooltip", "SURFBOARD_STACK_TOOLTIP"), ("plate", "SURFBOARD_STACK_PLATE")] {
            if std::env::var_os(key).is_none_or(|s| s.is_empty()) {
                command.env(key, style[name].to_string());
            }
        }
    }
    let path = |p: &Option<PathBuf>| p.clone().map(|p| absolute(p).into_os_string()).unwrap_or_default();
    let limit = launch.limit.unwrap_or(if launch.grid { 50 } else { 8 });
    command
        .env("SURFBOARD_STACK_FOLDER", absolute(launch.folder.clone()))
        .env("SURFBOARD_STACK_VIEW", if launch.grid { "grid" } else { "fan" })
        .env("SURFBOARD_STACK_X", format_float(launch.pin_x))
        .env("SURFBOARD_STACK_BOTTOM", launch.bottom.to_string())
        .env("SURFBOARD_STACK_TIMEOUT", launch.timeout.to_string())
        .env("SURFBOARD_STACK_LIMIT", limit.to_string())
        .env("SURFBOARD_STACK_SORT", launch.sort.name())
        .env("SURFBOARD_STACK_BACKEND", &runtime.backend)
        .env("SURFBOARD_STACK_CACHE", path(&launch.cache))
        .env("SURFBOARD_STACK_CAPTURE", path(&launch.capture));
    command
}

/// Quickshell under its own process name, so process monitors tell the dock,
/// the stacks helper and Settings apart (all are the same Quickshell binary).
/// argv[0] carries the name into the command line. The kernel takes the
/// process name (`comm`, at most 15 bytes) from the path it executes, so the
/// exec goes through a symlink of that name in the runtime directory.
/// `/proc/<pid>/exe` still resolves to Quickshell: KWin's class for layer
/// surfaces, its Wayland grant lookup and Quickshell's crash handler (which
/// re-executes `/proc/self/exe`) see no change. Without a usable runtime
/// directory only argv[0] changes.
pub fn quickshell_command(quickshell: &Path, name: &str) -> Command {
    let mut command = named_quickshell(quickshell, name);
    // A MALLOC_CONF of the user's own wins. Ours is marked so the native
    // module can drop it once jemalloc has read it: files and apps opened
    // from a stack must not inherit it (stacks/native/processenv.cpp).
    if std::env::var_os("MALLOC_CONF").is_none() {
        command.env("MALLOC_CONF", MALLOC_CONF).env("SURFBOARD_MALLOC_CONF", "1");
    }
    command
}

fn named_quickshell(quickshell: &Path, name: &str) -> Command {
    // One folder per Quickshell binary: a development host on another one
    // never repoints the packaged dock's links between their creation and use.
    let target_dir = |dir: PathBuf| {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        quickshell.hash(&mut hasher);
        dir.join(format!("{:016x}", hasher.finish()))
    };
    let program = exec_dir().map(target_dir).and_then(|dir| exec_link(&dir, quickshell, name).ok());
    let mut command = Command::new(program.as_deref().unwrap_or(quickshell));
    command.arg0(name);
    command
}

fn exec_dir() -> Option<PathBuf> {
    if cfg!(test) {
        // Per test thread: tests run in parallel and each cleans up its own.
        let thread = format!("{:?}", std::thread::current().id()).replace(|c: char| !c.is_ascii_digit(), "");
        return Some(std::env::temp_dir().join(format!("surfboard-exec-test-{}-{thread}", std::process::id())));
    }
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|dir| !dir.is_empty())
        .map(|dir| PathBuf::from(dir).join("surfboard/exec"))
}

/// `dir/name` as a symlink to `target`, replaced atomically when it points
/// elsewhere (another Quickshell, a checkout's build).
fn exec_link(dir: &Path, target: &Path, name: &str) -> std::io::Result<PathBuf> {
    let link = dir.join(name);
    if std::fs::read_link(&link).is_ok_and(|current| current == target) {
        return Ok(link);
    }
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let staged = dir.join(format!(".{name}.{}", std::process::id()));
    let _ = std::fs::remove_file(&staged);
    std::os::unix::fs::symlink(target, &staged)?;
    std::fs::rename(&staged, &link)?;
    Ok(link)
}

/// Quickshell on another hosted shell of this runtime (`ui/<name>/shell.qml`:
/// the dock surface, Settings), speaking the host's JSON lines on stdio
/// (HostChannel lives in the native module) with lines up to `max_line`.
/// `process` is the name it runs under (`quickshell_command`).
pub fn hosted_shell(runtime: &Runtime, name: &str, process: &str, app_id: &str, max_line: usize) -> Result<Command, String> {
    let shell = runtime.ui.with_file_name(name).join("shell.qml");
    if !shell.is_file() {
        return Err(format!("missing {}", shell.display()));
    }
    let mut command = quickshell_command(&runtime.quickshell, process);
    command.arg("--path").arg(&shell);
    let mut imports = runtime.imports.clone().into_os_string();
    if let Some(existing) = std::env::var_os("QML_IMPORT_PATH").filter(|p| !p.is_empty()) {
        imports.push(":");
        imports.push(existing);
    }
    command
        .env("QML_IMPORT_PATH", imports)
        .env("QS_APP_ID", app_id)
        // HostChannel reads stdin only in a hosted process.
        .env("SURFBOARD_STACK_HOST", "1")
        .env("SURFBOARD_HOST_MAX_LINE", max_line.to_string());
    Ok(command)
}

fn format_float(value: f64) -> String {
    if value.fract() == 0.0 { format!("{value:.1}") } else { format!("{value}") }
}

const USAGE: &str = "usage: surfboard --stacks [--folder PATH] [--view fan|grid] [--limit N] \
[--sort name|added|modified|created|kind] [--pin-x X] [--bottom PX] [--cache DIR] [--capture PNG] [--timeout MS] [--host] [--check]";

/// `surfboard --stacks ...`: `--check` prints the resolved runtime, `--host`
/// runs the resident helper protocol on stdin/stdout, otherwise a standalone
/// stack opens on `--folder` (default ~/Downloads).
pub fn cli(args: impl Iterator<Item = OsString>) -> i32 {
    let (launch, check) = match parse(args) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("{USAGE}\nsurfboard --stacks: error: {error}");
            return 2;
        }
    };
    let executable = std::env::current_exe().unwrap_or_default();
    let runtime = match resolve(&executable, &|key| std::env::var_os(key)) {
        Ok(runtime) => runtime,
        Err(error) => {
            if launch.host {
                // The dock shows this reason instead of a generic startup failure.
                println!("{}", serde_json::json!({"event": "failed", "error": error}));
            }
            eprintln!("surfboard --stacks: error: {error}");
            return 2;
        }
    };
    if check {
        println!("{}", check_json(&runtime));
        return 0;
    }
    start(command(&runtime, &launch), &runtime.quickshell)
}

/// `--check`'s report of the resolved runtime.
fn check_json(runtime: &Runtime) -> serde_json::Value {
    let text = |path: &Path| path.to_string_lossy().into_owned();
    serde_json::json!({
        "binary": text(&runtime.quickshell), "imports": text(&runtime.imports),
        "backend": text(&runtime.backend), "ui": text(&runtime.ui),
    })
}

/// Become Quickshell; only a failure returns.
fn start(mut command: Command, quickshell: &Path) -> i32 {
    use std::os::unix::process::CommandExt;
    let error = command.exec();
    eprintln!("surfboard --stacks: could not start {}: {error}", quickshell.display());
    1
}

fn parse(mut args: impl Iterator<Item = OsString>) -> Result<(Launch, bool), String> {
    let mut launch = Launch { host: false, ..Launch::host() };
    let mut check = false;
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().into_owned();
        // `--name=value` split on bytes: a folder need not be UTF-8.
        let bytes = arg.as_bytes();
        let (name, inline) = match bytes.iter().position(|&b| b == b'=') {
            Some(at) => (
                String::from_utf8_lossy(&bytes[..at]).into_owned(),
                Some(OsString::from_vec(bytes[at + 1..].to_vec())),
            ),
            None => (text.clone(), None),
        };
        let mut value = || inline.clone().or_else(|| args.next()).ok_or(format!("{name} expects a value"));
        let number = |v: OsString| v.to_string_lossy().parse::<f64>().map_err(|_| format!("{name}: not a number"));
        match name.as_str() {
            "--host" => launch.host = true,
            "--check" => check = true,
            "--folder" => launch.folder = PathBuf::from(value()?),
            "--view" => {
                launch.grid = match value()?.to_str() {
                    Some("grid") => true,
                    Some("fan") => false,
                    _ => return Err("--view must be fan or grid".into()),
                }
            }
            "--limit" => {
                let limit = number(value()?)?;
                if !(1.0..=50.0).contains(&limit) || limit.fract() != 0.0 {
                    return Err("--limit must be between 1 and 50".into());
                }
                launch.limit = Some(limit as u32);
            }
            "--sort" => {
                let sort = serde_json::Value::String(value()?.to_string_lossy().into_owned());
                launch.sort = serde_json::from_value(sort)
                    .map_err(|_| "--sort must be name, added, modified, created or kind")?;
            }
            "--pin-x" => {
                launch.pin_x = number(value()?)?;
                if !launch.pin_x.is_finite() {
                    return Err("--pin-x must be finite".into());
                }
            }
            "--bottom" | "--timeout" => {
                let amount = number(value()?)?;
                if amount < 0.0 || amount.fract() != 0.0 {
                    return Err("--bottom and --timeout must be nonnegative".into());
                }
                if name == "--bottom" { launch.bottom = amount as u32 } else { launch.timeout = amount as u32 }
            }
            "--cache" => launch.cache = Some(PathBuf::from(value()?)),
            "--capture" => launch.capture = Some(PathBuf::from(value()?)),
            _ => return Err(format!("unrecognized argument: {text}")),
        }
    }
    Ok((launch, check))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::fs;

    struct Fixture {
        root: PathBuf,
        env: HashMap<String, OsString>,
    }

    fn touch(path: &Path, mode: u32) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("surfboard runtime {name} {}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            // The system Quickshell, found on PATH.
            touch(&root.join("bin/quickshell"), 0o755);
            let env = HashMap::from([("PATH".to_string(), root.join("bin").into_os_string())]);
            Fixture { root, env }
        }

        /// A complete bundle and the binary that selects it.
        fn bundle(&self, development: bool) -> (PathBuf, PathBuf, PathBuf) {
            let (stacks, imports, executable, adapter) = if development {
                touch(&self.root.join("Cargo.toml"), 0o644);
                let stacks = self.root.join("stacks");
                let target = self.root.join("target/debug");
                (stacks, self.root.join("build/stacks-native"), target.join("surfboard"), target.join("surfboard-stack-folder"))
            } else {
                let stacks = self.root.join("usr/lib/surfboard/stacks");
                let adapter = self.root.join("usr/lib/surfboard/surfboard-stack-folder");
                (stacks.clone(), stacks.join("qml"), self.root.join("usr/bin/surfboard"), adapter)
            };
            let module = imports.join("Surfboard/Stacks/Native");
            for file in [stacks.join("ui/shell.qml"), module.join("qmldir"), module.join("libstacks-nativeplugin.so"),
                         if development { imports.join("libstacks-native.so") } else { module.join("libstacks-native.so") }] {
                touch(&file, 0o644);
            }
            touch(&adapter, 0o755);
            touch(&executable, 0o755);
            (stacks, imports, executable)
        }

        fn resolve(&self, executable: &Path, extra: &[(&str, OsString)]) -> Result<Runtime, String> {
            let mut env = self.env.clone();
            env.extend(extra.iter().map(|(k, v)| (k.to_string(), v.clone())));
            resolve(executable, &|key| env.get(key).cloned())
        }

        /// Fake installed Qt libraries and the bundle's record of its build Qt.
        fn qt(&self, installed: &str, manifest: &str) -> (PathBuf, OsString) {
            let (stacks, _, executable) = self.bundle(false);
            let libraries = self.root.join("lib");
            fs::create_dir_all(&libraries).unwrap();
            for library in ["Qt6Core", "Qt6Quick", "Qt6WaylandClient"] {
                touch(&libraries.join(format!("lib{library}.so.{installed}")), 0o644);
                let link = libraries.join(format!("lib{library}.so.6"));
                let _ = fs::remove_file(&link);
                std::os::unix::fs::symlink(format!("lib{library}.so.{installed}"), &link).unwrap();
            }
            fs::write(
                stacks.join("qt-versions.json"),
                serde_json::json!({"Qt6Core": manifest, "Qt6Quick": manifest, "Qt6WaylandClient": manifest}).to_string(),
            )
            .unwrap();
            (executable, libraries.into_os_string())
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn installed_bundle_is_relocatable_even_inside_a_checkout() {
        let fixture = Fixture::new("installed");
        touch(&fixture.root.join("Cargo.toml"), 0o644);
        let (stacks, imports, executable) = fixture.bundle(false);
        let runtime = fixture.resolve(&executable, &[]).unwrap();
        assert_eq!(runtime.quickshell, fixture.root.join("bin/quickshell"));
        assert_eq!(runtime.imports, imports);
        assert_eq!(runtime.backend, fixture.root.join("usr/lib/surfboard/surfboard-stack-folder"));
        assert_eq!(runtime.ui, stacks.join("ui/shell.qml"));
    }

    #[test]
    fn development_uses_checkout_files_with_the_system_quickshell() {
        let fixture = Fixture::new("development");
        let (stacks, imports, executable) = fixture.bundle(true);
        let runtime = fixture.resolve(&executable, &[]).unwrap();
        assert_eq!(runtime.quickshell, fixture.root.join("bin/quickshell"));
        assert_eq!(runtime.imports, imports);
        assert_eq!(runtime.backend, fixture.root.join("target/debug/surfboard-stack-folder"));
        assert_eq!(runtime.ui, stacks.join("ui/shell.qml"));
    }

    #[test]
    fn missing_quickshell_asks_for_the_package() {
        for development in [false, true] {
            let fixture = Fixture::new(&format!("no quickshell {development}"));
            let (_, _, executable) = fixture.bundle(development);
            let error = fixture.resolve(&executable, &[("PATH", fixture.root.join("empty").into_os_string())]).unwrap_err();
            assert!(error.contains("install the quickshell package"), "{error}");
        }
    }

    #[test]
    fn missing_native_module_and_nonexecutable_override_are_actionable() {
        let fixture = Fixture::new("actionable");
        let (_, imports, executable) = fixture.bundle(false);
        let custom = fixture.root.join("custom quickshell");
        touch(&custom, 0o644);
        let error = fixture.resolve(&executable, &[("SURFBOARD_QUICKSHELL", custom.into_os_string())]).unwrap_err();
        assert!(error.contains("not executable"), "{error}");
        let absent = fixture.root.join("absent").into_os_string();
        let error = fixture.resolve(&executable, &[("SURFBOARD_QUICKSHELL", absent)]).unwrap_err();
        assert!(error.contains("missing") && error.ends_with("absent"), "{error}");
        fs::remove_file(imports.join("Surfboard/Stacks/Native/libstacks-native.so")).unwrap();
        let error = fixture.resolve(&executable, &[]).unwrap_err();
        assert!(error.contains("missing") && error.ends_with("libstacks-native.so"), "{error}");
    }

    #[test]
    fn the_folder_adapter_is_a_sibling_helper_unless_named() {
        let fixture = Fixture::new("adapter");
        let (_, _, executable) = fixture.bundle(true);
        let named = fixture.root.join("elsewhere/surfboard-stack-folder");
        touch(&named, 0o755);
        let runtime = fixture.resolve(&executable, &[("SURFBOARD_STACK_BACKEND", named.clone().into_os_string())]).unwrap();
        assert_eq!(runtime.backend, named);
        fs::set_permissions(&named, fs::Permissions::from_mode(0o644)).unwrap();
        let error = fixture.resolve(&executable, &[("SURFBOARD_STACK_BACKEND", named.into_os_string())]).unwrap_err();
        assert!(error.contains("not executable") && error.ends_with("surfboard-stack-folder"), "{error}");
        fs::remove_file(fixture.root.join("target/debug/surfboard-stack-folder")).unwrap();
        let error = fixture.resolve(&executable, &[]).unwrap_err();
        assert!(error.contains("missing") && error.ends_with("target/debug/surfboard-stack-folder"), "{error}");
    }

    #[test]
    fn a_newer_qt_than_the_build_passes_and_an_older_one_refuses() {
        let fixture = Fixture::new("qt update");
        for installed in ["6.11.1", "6.11.2", "6.12.0", "7.0.0"] {
            let (executable, libraries) = fixture.qt(installed, "6.11.1");
            fixture.resolve(&executable, &[("LD_LIBRARY_PATH", libraries)]).unwrap();
        }
        // By number, not text: "6.9.0" sorts after "6.11.1" as a string.
        for (installed, built) in [("6.11.0", "6.11.1"), ("6.10.3", "6.11.1"), ("6.9.0", "6.11.1")] {
            let (executable, libraries) = fixture.qt(installed, built);
            let error = fixture.resolve(&executable, &[("LD_LIBRARY_PATH", libraries)]).unwrap_err();
            assert_eq!(
                error,
                format!("Surfboard was built with Qt {built}, and the installed Qt {installed} is older: update Qt or rebuild surfboard.")
            );
        }
        let (executable, libraries) = fixture.qt("6.11.0", "6.11.1");
        let manifest = fixture.root.join("usr/lib/surfboard/stacks/qt-versions.json");
        fs::write(&manifest, "[").unwrap();
        let error = fixture.resolve(&executable, &[("LD_LIBRARY_PATH", libraries.clone())]).unwrap_err();
        assert!(error.contains("unreadable qt-versions.json"), "{error}");
        fs::remove_file(&manifest).unwrap();
        fixture.resolve(&executable, &[("LD_LIBRARY_PATH", libraries)]).unwrap();
    }

    #[test]
    fn unknown_installed_qt_is_not_reported_as_a_mismatch() {
        let fixture = Fixture::new("qt unknown");
        fixture.qt("6.11.1", "6.11.1");
        let empty = fixture.root.join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert_eq!(installed_qt("Qt6Core", std::slice::from_ref(&empty)), None);
        touch(&empty.join("libQt6Core.so.6"), 0o644); // unversioned file name
        assert_eq!(installed_qt("Qt6Core", std::slice::from_ref(&empty)), None);
        check_qt(&fixture.root.join("usr/lib/surfboard/stacks/qt-versions.json"), &[empty]).unwrap();
    }

    #[test]
    fn explicit_binary_override_preserves_bundle_resources() {
        let fixture = Fixture::new("override");
        let (_, imports, executable) = fixture.bundle(false);
        let custom = fixture.root.join("custom quickshell");
        touch(&custom, 0o755);
        let runtime = fixture.resolve(&executable, &[("SURFBOARD_QUICKSHELL", custom.clone().into_os_string())]).unwrap();
        assert_eq!((runtime.quickshell, runtime.imports), (custom, imports));
    }

    #[test]
    fn installed_stacks_follow_the_binary_prefix() {
        assert_eq!(root_for(Path::new("/usr/bin/surfboard")), (PathBuf::from("/usr/lib/surfboard/stacks"), false));
        assert_eq!(
            root_for(Path::new("/tmp/stage/usr/bin/surfboard")),
            (PathBuf::from("/tmp/stage/usr/lib/surfboard/stacks"), false)
        );
    }

    #[test]
    fn development_binaries_use_their_own_checkout() {
        let fixture = Fixture::new("checkout");
        touch(&fixture.root.join("Cargo.toml"), 0o644);
        for binary in ["target/debug/surfboard", "target/release/surfboard", "target/x86_64-unknown-linux-gnu/release/surfboard"] {
            assert_eq!(root_for(&fixture.root.join(binary)), (fixture.root.join("stacks"), true));
        }
        // A staged package inside the checkout still selects its own bundle.
        assert_eq!(
            root_for(&fixture.root.join("packaging/pkg/usr/bin/surfboard")),
            (fixture.root.join("packaging/pkg/usr/lib/surfboard/stacks"), false)
        );
    }

    fn args(list: &[&str]) -> impl Iterator<Item = OsString> {
        list.iter().map(OsString::from).collect::<Vec<_>>().into_iter()
    }

    #[test]
    fn options_match_the_old_launcher() {
        let (launch, check) = parse(args(&[])).unwrap();
        assert_eq!((launch.host, launch.grid, launch.limit, launch.bottom, check), (false, false, None, 90, false));
        assert_eq!(launch.folder, home().join("Downloads"));
        let (launch, check) = parse(args(&["--host", "--view", "grid", "--limit=20", "--pin-x", "1300.5", "--bottom",
                                           "0", "--timeout", "14000", "--cache", "c", "--capture", "p.png", "--check",
                                           "--sort", "kind"]))
            .unwrap();
        assert!(launch.host && launch.grid && check);
        assert_eq!(launch.sort, crate::stack_settings::Sort::Kind);
        assert_eq!((launch.limit, launch.pin_x, launch.bottom, launch.timeout), (Some(20), 1300.5, 0, 14000));
        assert_eq!((launch.cache, launch.capture), (Some(PathBuf::from("c")), Some(PathBuf::from("p.png"))));
        for bad in [&["--limit", "51"][..], &["--limit", "0"], &["--bottom", "-1"], &["--pin-x", "inf"],
                    &["--view", "list"], &["--folder"], &["--nope"], &["--sort", "size"]] {
            assert!(parse(args(bad)).is_err(), "{bad:?}");
        }
        // Folder names are bytes, in either form.
        let name = OsStr::from_bytes(b"/tmp/caf\xe9=x");
        let mut inline = OsString::from("--folder=");
        inline.push(name);
        for list in [vec![inline], vec!["--folder".into(), name.to_os_string()]] {
            assert_eq!(parse(list.into_iter()).unwrap().0.folder, Path::new(name));
        }
    }

    #[test]
    fn check_reports_and_a_failed_start_explains_itself() {
        let fixture = Fixture::new("check");
        let (_, _, executable) = fixture.bundle(false);
        let runtime = fixture.resolve(&executable, &[]).unwrap();
        let report = check_json(&runtime);
        assert_eq!(report["backend"], runtime.backend.to_string_lossy().as_ref());
        assert_eq!(report["binary"], runtime.quickshell.to_string_lossy().as_ref());
        // exec of a missing program returns instead of replacing this process.
        let missing = fixture.root.join("missing quickshell");
        assert_eq!(start(Command::new(&missing), &missing), 1);
    }

    #[test]
    fn exec_links_follow_their_target() {
        let dir = std::env::temp_dir().join(format!("surfboard-exec-link-{}", std::process::id()));
        let first = Path::new("/usr/bin/true");
        let link = exec_link(&dir, first, "surfboard-dock").unwrap();
        assert_eq!(link, dir.join("surfboard-dock"));
        assert_eq!(std::fs::read_link(&link).unwrap(), first);
        // Reused as is, then repointed in place for another Quickshell.
        assert_eq!(exec_link(&dir, first, "surfboard-dock").unwrap(), link);
        let second = Path::new("/usr/bin/false");
        exec_link(&dir, second, "surfboard-dock").unwrap();
        assert_eq!(std::fs::read_link(&link).unwrap(), second);
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        // Each Quickshell binary gets its own folder of links.
        let a = quickshell_command(Path::new("/usr/bin/true"), "surfboard-dock");
        let b = quickshell_command(Path::new("/usr/bin/false"), "surfboard-dock");
        assert_ne!(a.get_program(), b.get_program());
        assert_eq!(std::fs::read_link(a.get_program()).unwrap(), Path::new("/usr/bin/true"));
        // A started command really runs under the link's name.
        let output = quickshell_command(Path::new("/usr/bin/sh"), "surfboard-probe")
            .args(["-c", "cat /proc/$$/comm; printf '%s\\n' \"$0\""])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "surfboard-probe\nsurfboard-probe\n");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(exec_dir().unwrap());
    }

    #[test]
    fn a_hosted_launch_gets_the_helper_environment() {
        let fixture = Fixture::new("environment");
        let (_, imports, executable) = fixture.bundle(true);
        let runtime = fixture.resolve(&executable, &[]).unwrap();
        let command = command(&runtime, &Launch::host());
        let env: HashMap<_, _> = command
            .get_envs()
            .map(|(k, v)| (k.to_string_lossy().into_owned(), v.map(|v| v.to_string_lossy().into_owned())))
            .collect();
        let get = |key: &str| env.get(key).cloned().flatten().unwrap_or_default();
        // Started through a symlink named for process monitors.
        let program = Path::new(command.get_program());
        assert_eq!(program.file_name(), Some(OsStr::new(STACKS_PROCESS)));
        assert_eq!(std::fs::read_link(program).unwrap(), fixture.root.join("bin/quickshell"));
        assert_eq!(command.get_args().collect::<Vec<_>>(), [OsStr::new("--path"), runtime.ui.as_os_str()]);
        assert_eq!(get("SURFBOARD_STACK_HOST"), "1");
        assert_eq!(get("QS_APP_ID"), "surfboard-stacks");
        if std::env::var_os("MALLOC_CONF").is_none() {
            assert_eq!((get("MALLOC_CONF"), get("SURFBOARD_MALLOC_CONF")), (MALLOC_CONF.into(), "1".into()));
        }
        assert!(get("QML_IMPORT_PATH").starts_with(&*imports.to_string_lossy()));
        assert_eq!(get("SURFBOARD_STACK_BACKEND"), runtime.backend.to_string_lossy());
        assert_eq!((get("SURFBOARD_STACK_VIEW"), get("SURFBOARD_STACK_LIMIT")), ("fan".into(), "8".into()));
        assert_eq!(get("SURFBOARD_STACK_SORT"), "modified");
        assert_eq!((get("SURFBOARD_STACK_X"), get("SURFBOARD_STACK_BOTTOM")), ("-1.0".into(), "90".into()));
        assert!(!env.contains_key("SURFBOARD_STACK_TOOLTIP"), "hosted style comes with the first opening");
        let _ = std::fs::remove_dir_all(exec_dir().unwrap());
    }
}
