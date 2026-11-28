//! The two shared-mime-info lookups the host made through GIO, without GIO
//! (docs/gtk-free-host.md): `g_content_type_guess(name, "", 0)` and the first
//! name of `g_content_type_get_icon`. Both read the `mime.cache` files as
//! GLib 2.90's xdgmime does (xdgmimecache.c), so the answers are the same:
//! xdgmime answers from the caches alone once any directory has one.
//! The caches are mapped, not read, as xdgmime maps them.

use std::path::{Path, PathBuf};

/// A mapped `mime.cache`.
struct Cache {
    data: &'static [u8],
}

impl Cache {
    fn open(path: &Path) -> Option<Self> {
        use std::os::fd::AsRawFd;
        let file = std::fs::File::open(path).ok()?;
        let len = file.metadata().ok()?.len() as usize;
        if len < 40 {
            return None;
        }
        // SAFETY: a read-only private mapping of a whole regular file, kept
        // for the process's life (the slice is 'static because it is never
        // unmapped). update-mime-database replaces caches by renaming.
        let data = unsafe {
            let ptr = libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_PRIVATE, file.as_raw_fd(), 0);
            if ptr == libc::MAP_FAILED {
                return None;
            }
            std::slice::from_raw_parts(ptr as *const u8, len)
        };
        // Major version 1, minor 1 or 2, as xdgmime accepts.
        let (major, minor) = (u16::from_be_bytes([data[0], data[1]]), u16::from_be_bytes([data[2], data[3]]));
        (major == 1 && (1..=2).contains(&minor)).then_some(Self { data })
    }

    fn u32_at(&self, offset: usize) -> Option<u32> {
        let bytes = self.data.get(offset..offset + 4)?;
        Some(u32::from_be_bytes(bytes.try_into().ok()?))
    }

    fn str_at(&self, offset: u32) -> Option<&'static [u8]> {
        let rest = self.data.get(offset as usize..)?;
        let end = rest.iter().position(|&b| b == 0)?;
        Some(&rest[..end])
    }

    /// The list at header slot `slot`: (entry count, first entry offset).
    fn list(&self, slot: usize, entry: usize) -> Option<(u32, usize)> {
        let offset = self.u32_at(slot)? as usize;
        let count = self.u32_at(offset)?;
        (offset + 4 + count as usize * entry <= self.data.len()).then_some((count, offset + 4))
    }
}

fn caches() -> &'static [Cache] {
    static CACHES: std::sync::OnceLock<Vec<Cache>> = std::sync::OnceLock::new();
    CACHES.get_or_init(|| {
        let mut dirs: Vec<PathBuf> = vec![crate::xdg::user_data_dir().join("mime")];
        dirs.extend(crate::xdg::system_data_dirs().into_iter().map(|dir| dir.join("mime")));
        dirs.iter().filter_map(|dir| Cache::open(&dir.join("mime.cache"))).collect()
    })
}

#[derive(Clone, Copy)]
struct Weighted {
    mime: &'static [u8],
    weight: u32,
}

/// `cache_glob_lookup_literal`.
fn lookup_literal(caches: &[Cache], name: &[u8], case_sensitive_check: bool) -> Option<&'static [u8]> {
    for cache in caches {
        let Some((count, first)) = cache.list(12, 12) else { continue };
        let (mut min, mut max) = (0i64, count as i64 - 1);
        while max >= min {
            let mid = (min + max) / 2;
            let entry = first + 12 * mid as usize;
            let literal = cache.str_at(cache.u32_at(entry)?)?;
            match literal.cmp(name) {
                std::cmp::Ordering::Less => min = mid + 1,
                std::cmp::Ordering::Greater => max = mid - 1,
                std::cmp::Ordering::Equal => {
                    let weight = cache.u32_at(entry + 8)?;
                    if case_sensitive_check || weight & 0x100 == 0 {
                        return cache.str_at(cache.u32_at(entry + 4)?);
                    }
                    return None;
                }
            }
        }
    }
    None
}

/// `cache_glob_node_lookup_suffix`: matches at the deepest node only.
fn lookup_suffix_node(
    cache: &Cache,
    count: u32,
    offset: usize,
    name: &[u8],
    mut len: usize,
    case_sensitive_check: bool,
    out: &mut Vec<Weighted>,
    limit: usize,
) -> usize {
    // A C `char`, sign-extended, as xdgmime widens it.
    let character = name[len - 1] as i8 as i32 as u32;
    let (mut min, mut max) = (0i64, count as i64 - 1);
    while max >= min {
        let mid = (min + max) / 2;
        let node = offset + 12 * mid as usize;
        let Some(match_char) = cache.u32_at(node) else { return 0 };
        if match_char < character {
            min = mid + 1;
        } else if match_char > character {
            max = mid - 1;
        } else {
            len -= 1;
            let (Some(children), Some(child_offset)) = (cache.u32_at(node + 4), cache.u32_at(node + 8)) else { return 0 };
            let child_offset = child_offset as usize;
            if child_offset + children as usize * 12 > cache.data.len() {
                return 0;
            }
            let mut n = 0;
            if len > 0 {
                n = lookup_suffix_node(cache, children, child_offset, name, len, case_sensitive_check, out, limit);
            }
            if n == 0 {
                let mut i = 0;
                while n < limit && i < children as usize {
                    let child = child_offset + 12 * i;
                    if cache.u32_at(child) != Some(0) {
                        break;
                    }
                    let (Some(mime), Some(weight)) = (cache.u32_at(child + 4), cache.u32_at(child + 8)) else { break };
                    if case_sensitive_check || weight & 0x100 == 0 {
                        if let Some(mime) = cache.str_at(mime) {
                            out.push(Weighted { mime, weight: weight & 0xff });
                            n += 1;
                        }
                    }
                    i += 1;
                }
            }
            return n;
        }
    }
    0
}

/// `cache_glob_lookup_suffix`, summed over the caches.
fn lookup_suffix(caches: &[Cache], name: &[u8], case_sensitive_check: bool, out: &mut Vec<Weighted>, limit: usize) {
    if name.is_empty() {
        return;
    }
    for cache in caches {
        if out.len() >= limit {
            break;
        }
        let Some(offset) = cache.u32_at(16) else { continue };
        let (Some(count), Some(first)) = (cache.u32_at(offset as usize), cache.u32_at(offset as usize + 4)) else { continue };
        let room = limit - out.len();
        lookup_suffix_node(cache, count, first as usize, name, name.len(), case_sensitive_check, out, room);
    }
}

/// `cache_glob_lookup_fnmatch`.
fn lookup_fnmatch(caches: &[Cache], name: &[u8], case_sensitive_check: bool, out: &mut Vec<Weighted>, limit: usize) {
    for cache in caches {
        let Some((count, first)) = cache.list(20, 12) else { continue };
        for j in 0..count as usize {
            if out.len() >= limit {
                return;
            }
            let entry = first + 12 * j;
            let (Some(glob), Some(mime), Some(weight)) = (cache.u32_at(entry), cache.u32_at(entry + 4), cache.u32_at(entry + 8)) else {
                continue;
            };
            if !(case_sensitive_check || weight & 0x100 == 0) {
                continue;
            }
            let (Some(glob), Some(mime)) = (cache.str_at(glob), cache.str_at(mime)) else { continue };
            if fnmatch(glob, name) {
                out.push(Weighted { mime, weight: weight & 0xff });
            }
        }
    }
}

/// `cache_glob_lookup_file_name`, at most 10 types, heaviest first.
fn types_for_name(caches: &[Cache], name: &[u8]) -> Vec<String> {
    let lower = name.to_ascii_lowercase();
    if let Some(mime) = lookup_literal(caches, &lower, false).or_else(|| lookup_literal(caches, name, true)) {
        return vec![String::from_utf8_lossy(mime).into_owned()];
    }
    const LIMIT: usize = 10;
    let mut found = Vec::new();
    lookup_suffix(caches, &lower, false, &mut found, LIMIT);
    if found.len() < 2 {
        lookup_suffix(caches, name, true, &mut found, LIMIT);
    }
    if found.is_empty() {
        lookup_fnmatch(caches, &lower, false, &mut found, LIMIT);
    }
    if found.len() < 2 {
        lookup_fnmatch(caches, name, true, &mut found, LIMIT);
    }
    let mut unique: Vec<Weighted> = Vec::new();
    for hit in found {
        match unique.iter_mut().find(|seen| seen.mime == hit.mime) {
            Some(seen) => seen.weight = seen.weight.max(hit.weight),
            None => unique.push(hit),
        }
    }
    unique.sort_by(|a, b| b.weight.cmp(&a.weight));
    unique.into_iter().map(|hit| String::from_utf8_lossy(hit.mime).into_owned()).collect()
}

/// `g_content_type_guess(filename, data, 0)` with non-NULL empty data: a
/// trailing slash is a directory, one name match is it, and anything else
/// takes the empty data's sniffed type, `application/x-zerosize`.
pub fn guess_from_name(filename: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let bytes = filename.as_os_str().as_bytes();
    if bytes.ends_with(b"/") {
        return "inode/directory".to_string();
    }
    let found = types_for_name(caches(), &crate::uri::path_basename(bytes));
    if found.len() == 1 {
        found[0].clone()
    } else {
        "application/x-zerosize".to_string()
    }
}

/// `fnmatch(pattern, name, 0)`: `*`, `?`, `[…]` (ranges, `!`/`^`), `\`.
fn fnmatch(pattern: &[u8], name: &[u8]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some((b'*', rest)) => (0..=name.len()).any(|skip| fnmatch(rest, &name[skip..])),
        Some((b'?', rest)) => !name.is_empty() && fnmatch(rest, &name[1..]),
        Some((b'[', rest)) => {
            let Some((&c, name_rest)) = name.split_first() else { return false };
            let (negate, mut set) = match rest.first() {
                Some(b'!' | b'^') => (true, &rest[1..]),
                _ => (false, rest),
            };
            let mut matched = false;
            let mut first = true;
            loop {
                match set {
                    [] => return false,
                    [b']', tail @ ..] if !first => {
                        set = tail;
                        break;
                    }
                    [low, b'-', high, tail @ ..] if *high != b']' => {
                        matched |= (*low..=*high).contains(&c);
                        set = tail;
                    }
                    [one, tail @ ..] => {
                        matched |= *one == c;
                        set = tail;
                    }
                }
                first = false;
            }
            matched != negate && fnmatch(set, name_rest)
        }
        Some((b'\\', [escaped, rest @ ..])) => name.first() == Some(escaped) && fnmatch(rest, &name[1..]),
        Some((&literal, rest)) => name.first() == Some(&literal) && fnmatch(rest, &name[1..]),
    }
}

/// The first name of `g_content_type_get_icon(mime)`: the database's own
/// icon for the type (`_xdg_mime_cache_get_icon`, the first cache that has
/// one), else the type with `/` turned into `-`.
pub fn icon_name(mime: &str) -> String {
    for cache in caches() {
        let Some((count, first)) = cache.list(32, 8) else { continue };
        let (mut min, mut max) = (0i64, count as i64 - 1);
        while max >= min {
            let mid = (min + max) / 2;
            let entry = first + 8 * mid as usize;
            let Some(listed) = cache.u32_at(entry).and_then(|offset| cache.str_at(offset)) else { break };
            match listed.cmp(mime.as_bytes()) {
                std::cmp::Ordering::Less => min = mid + 1,
                std::cmp::Ordering::Greater => max = mid - 1,
                std::cmp::Ordering::Equal => {
                    if let Some(icon) = cache.u32_at(entry + 4).and_then(|offset| cache.str_at(offset)) {
                        return String::from_utf8_lossy(icon).into_owned();
                    }
                    break;
                }
            }
        }
    }
    mime.replace('/', "-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs_match_as_fnmatch_does() {
        assert!(fnmatch(b"[a-c]x?", b"bxy"));
        assert!(!fnmatch(b"[!a-c]x", b"bx"));
        assert!(fnmatch(b"README*", b"README.md"));
        assert!(fnmatch(b"*.[ch]", b"a.h"));
        assert!(!fnmatch(b"*.[ch]", b"a.o"));
    }

    #[test]
    fn the_system_database_answers_common_names() {
        if caches().is_empty() {
            return;
        }
        assert_eq!(guess_from_name(Path::new("notes.txt")), "text/plain");
        assert_eq!(guess_from_name(Path::new("dir/")), "inode/directory");
        assert_eq!(icon_name("x/not-a-type"), "x-not-a-type");
    }
}
