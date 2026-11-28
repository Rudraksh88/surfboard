//! The mounts GIO's volume monitor lists, without GIO (docs/gtk-free-host.md).
//! This system has no GVfs, so GIO's monitor is its Unix one alone
//! (gunixvolumemonitor.c): every mount in `/proc/self/mountinfo` that
//! `g_unix_mount_entry_guess_should_display` keeps (or that a user-mountable
//! `/etc/fstab` entry backs), named and iconed as `GUnixMount` names them,
//! in the monitor's own order (newly seen mounts in front). Ported from
//! GLib 2.90 gunixmounts.c, gunixmount.c, gunixvolume.c.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::Mutex;

/// One mount table entry (`GUnixMountEntry`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    pub mount_path: String,
    pub device_path: String,
    pub fs_type: String,
    pub options: String,
}

/// A mount as the Devices group shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    pub name: String,
    pub icon: &'static str,
    pub uri: String,
}

/// `\NNN` octal escapes, as the kernel writes spaces and tabs in mountinfo.
fn unescape_octal(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() && bytes[i + 1..i + 4].iter().all(|b| (b'0'..=b'7').contains(b)) {
            out.push((bytes[i + 1] - b'0') * 64 + (bytes[i + 2] - b'0') * 8 + (bytes[i + 3] - b'0'));
            i += 4;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `/proc/self/mountinfo`'s entries, as libmount's mtab parse gives them.
pub fn parse_mountinfo(text: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let (head, tail) = line.split_once(" - ")?;
            let head: Vec<&str> = head.split(' ').collect();
            let mut tail = tail.split(' ');
            let fs_type = tail.next()?;
            let source = tail.next().unwrap_or("none");
            let super_options = tail.next().unwrap_or("");
            let options = [head.get(5).copied().unwrap_or(""), super_options]
                .iter()
                .filter(|options| !options.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(",");
            Some(Entry {
                mount_path: unescape_octal(head.get(4)?),
                device_path: unescape_octal(source),
                fs_type: unescape_octal(fs_type),
                options,
            })
        })
        .collect()
}

/// User-mountable, non-loop `/etc/fstab` targets: `GUnixVolume`s.
pub fn parse_fstab_volumes(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let fields: Vec<&str> = line.split_whitespace().collect();
            let (source, target) = (unescape_octal(fields.first()?), unescape_octal(fields.get(1)?));
            if matches!(target.as_str(), "ignore" | "swap" | "none") {
                return None;
            }
            let fs_type = fields.get(2).copied().unwrap_or("");
            let options = fields.get(3).copied().unwrap_or("");
            let has = |name: &str| options.split(',').any(|option| option == name || option.starts_with(&format!("{name}=")));
            if has("bind") || has("rbind") {
                return None;
            }
            let user_mountable = fs_type == "supermount"
                || (has("user") && !options.contains("user_xattr"))
                || has("users")
                || has("owner");
            ((user_mountable || source.starts_with("/vol/")) && !has("loop")).then_some(target)
        })
        .collect()
}

const SYSTEM_FS: &[&str] = &[
    "adfs", "afs", "auto", "autofs", "autofs4", "cgroup", "cgroup2", "configfs", "cxfs", "debugfs", "devfs",
    "devpts", "devtmpfs", "ecryptfs", "fdescfs", "fuse.gvfsd-fuse", "fuse.portal", "fusectl", "gfs", "gfs2",
    "gpfs", "hugetlbfs", "kernfs", "linprocfs", "linsysfs", "lustre", "lustre_lite", "mfs", "mqueue", "ncpfs",
    "nfsd", "nullfs", "ocfs2", "overlay", "proc", "procfs", "pstore", "ptyfs", "rootfs", "rpc_pipefs",
    "securityfs", "selinuxfs", "sysfs", "tmpfs", "usbfs",
];
const SYSTEM_DEVICES: &[&str] = &["/dev/loop", "/dev/vn", "devpts", "nfsd", "none", "sunrpc"];
/// `system_mount_paths`, the FHS top-level directories GIO never shows.
const SYSTEM_PATHS: &[&str] = &[
    "/", "/bin", "/boot", "/compat/linux/proc", "/compat/linux/sys", "/dev", "/etc", "/home", "/lib", "/lib32",
    "/lib64", "/libx32", "/live/cow", "/live/image", "/media", "/mnt", "/net", "/opt", "/proc", "/rescue",
    "/root", "/run", "/sbin", "/srv", "/sys", "/tmp", "/usr", "/usr/X11R6", "/usr/local", "/usr/obj",
    "/usr/ports", "/usr/src", "/usr/xobj", "/var", "/var/crash", "/var/local", "/var/log", "/var/log/audit",
    "/var/mail", "/var/run", "/var/tmp",
];

fn system_internal(entry: &Entry) -> bool {
    let path = entry.mount_path.as_str();
    SYSTEM_PATHS.contains(&path)
        || ["/dev/", "/proc/", "/sys/"].iter().any(|prefix| path.starts_with(prefix))
        || path.ends_with("/.gvfs")
        || SYSTEM_FS.contains(&entry.fs_type.as_str())
        || SYSTEM_DEVICES.contains(&entry.device_path.as_str())
}

fn accessible(path: &str) -> bool {
    let Ok(path) = std::ffi::CString::new(path) else { return false };
    // SAFETY: a NUL-terminated path.
    unsafe { libc::access(path.as_ptr(), libc::R_OK | libc::X_OK) == 0 }
}

/// `g_unix_mount_entry_guess_should_display`.
fn should_display(entry: &Entry, user: &str, home: &str, root: bool) -> bool {
    if system_internal(entry) {
        return false;
    }
    let path = entry.mount_path.as_str();
    if path.contains("/.") {
        return false;
    }
    let runtime = match path.strip_prefix("/run/media/") {
        Some(_) if root => true,
        Some(rest) => rest.strip_prefix(user).is_some_and(|rest| rest.starts_with('/')),
        None => false,
    };
    if runtime || path.starts_with("/media/") {
        let parent = Path::new(path).parent().map(|parent| parent.to_string_lossy().into_owned()).unwrap_or_default();
        if parent.starts_with("/media/") && !accessible(&parent) {
            return false;
        }
        if entry.device_path.starts_with('/') {
            use std::os::unix::fs::FileTypeExt;
            let block = std::fs::metadata(&entry.device_path).is_ok_and(|meta| meta.file_type().is_block_device());
            if block && !accessible(path) {
                return false;
            }
        }
        return true;
    }
    path.strip_prefix(home).is_some_and(|rest| rest.starts_with('/'))
}

/// `guess_mount_type` then `type_to_icon(…, FALSE, FALSE)`.
fn icon(entry: &Entry) -> &'static str {
    let device = entry.device_path.as_str();
    let basename = String::from_utf8_lossy(&crate::uri::path_basename(entry.mount_path.as_bytes())).into_owned();
    match entry.fs_type.as_str() {
        "udf" | "iso9660" | "cd9660" => return "media-optical",
        "nfs" | "nfs4" => return "folder-remote",
        _ => {}
    }
    if ["/vol/dev/diskette/", "/dev/fd", "/dev/floppy"].iter().any(|p| device.starts_with(p)) {
        return "media-floppy";
    }
    if ["/dev/cdrom", "/dev/acd", "/dev/cd"].iter().any(|p| device.starts_with(p)) {
        return "media-optical";
    }
    if device.starts_with("/vol/") {
        let name = entry.mount_path.get(1..).unwrap_or("");
        return if name.starts_with("cdrom") {
            "media-optical"
        } else if name.starts_with("floppy") || name.starts_with("rmdisk") || name.starts_with("jaz") {
            "media-floppy"
        } else if name.starts_with("memstick") {
            "media-flash"
        } else {
            "drive-harddisk"
        };
    }
    let starts = |prefixes: &[&str]| prefixes.iter().any(|p| basename.starts_with(p));
    if starts(&["cdr", "cdwriter", "burn", "dvdr"]) {
        "media-optical"
    } else if starts(&["floppy", "zip", "jaz"]) {
        "media-floppy"
    } else if starts(&["camera"]) {
        "camera-photo"
    } else if starts(&["memstick", "memory_stick", "ram"]) {
        "media-flash"
    } else if starts(&["ipod"]) {
        "multimedia-player"
    } else {
        "drive-harddisk"
    }
}

fn to_mount(entry: &Entry) -> Mount {
    let name = if entry.mount_path == "/" {
        "Filesystem root".to_string()
    } else {
        String::from_utf8_lossy(&crate::uri::path_basename(entry.mount_path.as_bytes())).into_owned()
    };
    Mount { name, icon: icon(entry), uri: crate::uri::File::for_path(&entry.mount_path).uri() }
}

/// The monitor's state between reads: the last table and its mounts, in
/// the monitor's order.
#[derive(Default)]
struct Monitor {
    last: Vec<Entry>,
    mounts: Vec<(String, Mount)>,
}

impl Monitor {
    /// `update_mounts`: diff the sorted table, drop the mounts gone, and put
    /// the new displayable ones in front.
    fn update(&mut self, mut entries: Vec<Entry>, volumes: &[String], user: &str, home: &str, root: bool) {
        entries.sort();
        let removed: Vec<&Entry> = self.last.iter().filter(|entry| entries.binary_search(entry).is_err()).collect();
        for entry in removed {
            if let Some(index) = self.mounts.iter().position(|(path, _)| *path == entry.mount_path) {
                self.mounts.remove(index);
            }
        }
        // `diff_sorted_lists` hands the new entries over last first, and each
        // goes in front: the new mounts lead, in table order.
        let added: Vec<&Entry> = entries.iter().filter(|entry| self.last.binary_search(entry).is_err()).collect();
        for entry in added.into_iter().rev() {
            let backed = volumes.contains(&entry.mount_path);
            if backed || should_display(entry, user, home, root) {
                self.mounts.insert(0, (entry.mount_path.clone(), to_mount(entry)));
            }
        }
        self.last = entries;
    }
}

static MONITOR: Mutex<Option<Monitor>> = Mutex::new(None);

/// `g_volume_monitor_get_mounts`: the system's mounts, re-read now.
pub fn mounts() -> Vec<Mount> {
    let entries = parse_mountinfo(&std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default());
    let volumes = parse_fstab_volumes(&std::fs::read_to_string("/etc/fstab").unwrap_or_default());
    let user = crate::xdg::user_name();
    let home = crate::xdg::home_dir();
    let home = String::from_utf8_lossy(home.as_os_str().as_bytes()).into_owned();
    // SAFETY: getuid cannot fail.
    let root = unsafe { libc::getuid() } == 0;
    let mut monitor = MONITOR.lock().unwrap();
    let monitor = monitor.get_or_insert_with(Monitor::default);
    monitor.update(entries, &volumes, &user, &home, root);
    monitor.mounts.iter().map(|(_, mount)| mount.clone()).collect()
}

/// Call `changed` (on a worker thread) whenever the mount table changes:
/// the kernel flags `/proc/self/mountinfo` with `POLLPRI`, as GIO's
/// `GUnixMountMonitor` watches it.
pub fn watch(changed: impl Fn() + Send + 'static) {
    std::thread::Builder::new()
        .name("mount-watch".into())
        .spawn(move || {
            use std::os::fd::AsRawFd;
            let Ok(file) = std::fs::File::open("/proc/self/mountinfo") else { return };
            loop {
                let mut poll = libc::pollfd { fd: file.as_raw_fd(), events: libc::POLLPRI | libc::POLLERR, revents: 0 };
                // SAFETY: one pollfd for an open file.
                let ready = unsafe { libc::poll(&mut poll, 1, -1) };
                if ready < 0 {
                    if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                        continue;
                    }
                    return;
                }
                if poll.revents & (libc::POLLPRI | libc::POLLERR) != 0 {
                    // Re-arm: the flag clears once the file is read again.
                    use std::io::{Read, Seek};
                    let mut file = &file;
                    let _ = file.seek(std::io::SeekFrom::Start(0));
                    let _ = file.read_to_end(&mut Vec::new());
                    changed();
                }
            }
        })
        .expect("the mount watcher can start");
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUNTINFO: &str = "\
22 1 259:2 / / rw,relatime shared:1 - ext4 /dev/test-none-2 rw
30 22 259:8 / /media/x rw,relatime shared:5 - ext4 /dev/test-none-8 rw
31 22 259:3 / /media/c rw,relatime shared:6 - fuseblk /dev/test-none-3 rw,user_id=0
32 22 0:40 / /home/u/sshfs\\040mount rw - fuse.sshfs host:/ rw
33 22 0:41 / /home/u/.hidden rw - fuse.sshfs host:/ rw
34 22 0:42 / /run/user/1000/doc rw - fuse.portal portal rw
35 22 0:43 / /home/u/tmp rw - tmpfs tmpfs rw
36 22 0:44 / /run/media/u/USB\\040STICK rw - vfat /dev/sdz1 rw
37 22 0:45 / /run/media/other/DISK rw - vfat /dev/sdy1 rw
38 22 0:46 / /home/u/cdrom rw - iso9660 /dev/sr0 ro
";

    #[test]
    fn displays_what_gio_displays_newest_first() {
        let mut monitor = Monitor::default();
        monitor.update(parse_mountinfo(MOUNTINFO), &[], "u", "/home/u", false);
        let names: Vec<&str> = monitor.mounts.iter().map(|(_, m)| m.name.as_str()).collect();
        // In mount path order at first.
        assert_eq!(names, ["cdrom", "sshfs mount", "c", "x", "USB STICK"]);
        let by = |name: &str| monitor.mounts.iter().find(|(_, m)| m.name == name).unwrap().1.clone();
        assert_eq!(by("x").icon, "drive-harddisk");
        assert_eq!(by("cdrom").icon, "media-optical");
        assert_eq!(by("USB STICK").uri, "file:///run/media/u/USB%20STICK");
        // A new mount goes in front; a gone one leaves.
        let later = MOUNTINFO.replace("30 22 259:8 / /media/x rw,relatime shared:5 - ext4 /dev/test-none-8 rw\n", "")
            + "39 22 0:47 / /media/new rw - ext4 /dev/sdx1 rw\n";
        monitor.update(parse_mountinfo(&later), &[], "u", "/home/u", false);
        let names: Vec<&str> = monitor.mounts.iter().map(|(_, m)| m.name.as_str()).collect();
        assert_eq!(names, ["new", "cdrom", "sshfs mount", "c", "USB STICK"]);
    }

    #[test]
    fn user_mountable_fstab_entries_back_hidden_mounts() {
        let volumes = parse_fstab_volumes(
            "# c\nUUID=a / ext4 defaults 0 1\n/dev/sdb1 /mnt/usb vfat user,noauto 0 0\n/dev/sdc1 /mnt/x ext4 user_xattr,user 0 0\n\
             /dev/sdd1 /mnt/xa ext4 user_xattr 0 0\n/img /mnt/loop iso9660 loop,users 0 0\n/a /mnt/b none bind,user 0 0\nUUID=s none swap defaults 0 0\n",
        );
        assert_eq!(volumes, ["/mnt/usb"]);
        let mut monitor = Monitor::default();
        monitor.update(parse_mountinfo("40 22 8:17 / /mnt/usb rw - vfat /dev/sdb1 rw\n"), &volumes, "u", "/home/u", false);
        assert_eq!(monitor.mounts[0].1.name, "usb");
    }
}
