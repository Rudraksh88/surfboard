use std::path::{Path, PathBuf};

#[derive(Clone, Default)]
pub struct Identity {
    pub name: String,
    pub executable: String,
    pub command: String,
    pub cgroup: String,
}

pub fn resolve(pid: u32) -> Identity {
    resolve_at(Path::new("/proc"), pid)
}

fn resolve_at(proc_root: &Path, pid: u32) -> Identity {
    let root = proc_root.join(pid.to_string());
    Identity {
        name: read_trimmed(root.join("comm")),
        executable: std::fs::read_link(root.join("exe"))
            .ok()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default(),
        command: std::fs::read(root.join("cmdline"))
            .ok()
            .map(|bytes| parse_cmdline(&bytes))
            .unwrap_or_default(),
        cgroup: std::fs::read_to_string(root.join("cgroup"))
            .ok()
            .map(|text| parse_cgroup(&text))
            .unwrap_or_default(),
    }
}

fn read_trimmed(path: PathBuf) -> String {
    std::fs::read_to_string(path)
        .map(|text| text.trim().to_string())
        .unwrap_or_default()
}

fn parse_cmdline(bytes: &[u8]) -> String {
    bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_cgroup(text: &str) -> String {
    text.lines()
        .filter_map(|line| line.splitn(3, ':').nth(2))
        .filter(|path| !path.is_empty())
        .collect::<Vec<_>>()
        .join(";")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nul_separated_command_line() {
        assert_eq!(
            parse_cmdline(b"/usr/bin/ghostty\0--class\0test\0"),
            "/usr/bin/ghostty --class test"
        );
    }

    #[test]
    fn extracts_paths_from_v1_and_v2_cgroups() {
        let text = "0::/user.slice/app.slice/app-ghostty.scope\n1:name=systemd:/legacy/path\n";
        assert_eq!(
            parse_cgroup(text),
            "/user.slice/app.slice/app-ghostty.scope;/legacy/path"
        );
    }

    #[test]
    fn resolves_available_proc_identity_fields() {
        let root =
            std::env::temp_dir().join(format!("svelte-dock-proc-test-{}", std::process::id()));
        let pid_root = root.join("42");
        std::fs::create_dir_all(&pid_root).unwrap();
        std::fs::write(pid_root.join("comm"), "ghostty\n").unwrap();
        std::fs::write(
            pid_root.join("cmdline"),
            b"/usr/bin/ghostty\0--gtk-single-instance\0",
        )
        .unwrap();
        std::fs::write(pid_root.join("cgroup"), "0::/app.slice/ghostty.scope\n").unwrap();

        let identity = resolve_at(&root, 42);
        assert_eq!(identity.name, "ghostty");
        assert_eq!(identity.command, "/usr/bin/ghostty --gtk-single-instance");
        assert_eq!(identity.cgroup, "/app.slice/ghostty.scope");
        assert!(identity.executable.is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
