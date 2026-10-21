//! The Grid's kind label for a file name, for Sort by Kind: what
//! QMimeDatabase::mimeTypeForFile(..., MatchExtension) finds and its
//! localized comment, first letter upper-cased (stacks/native/mimeicons.cpp).
//! Sorting by these words, not by the adapter's own MIME guess, keeps the
//! order in step with the labels shown. Reads shared-mime-info's `globs2` and
//! per-type XML from each mime directory, highest priority first, and
//! matches the way Qt's binary provider walks `mime.cache`: literal names,
//! then the reversed suffix tree (longest suffix wins, lowercased name before
//! the name as typed), then the remaining wildcard globs; a type a higher
//! directory marks `__NOGLOBS__` loses its globs below. Among the matches the
//! highest weight, then the longest pattern, then the first type by name,
//! resolved if it is an alias.

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// A MIME type by its index in the database's names.
pub type Type = usize;

const DIRECTORY: Type = 0;
const DEFAULT: Type = 1;

struct Glob {
    mime: Type,
    weight: u32,
    /// As written for a case-sensitive glob, lowercased otherwise.
    pattern: Vec<char>,
    case_sensitive: bool,
}

#[derive(Default)]
struct Node {
    /// Sorted by character once loaded.
    children: Vec<(char, usize)>,
    leaves: Vec<usize>,
}

#[derive(Default)]
struct Provider {
    dir: PathBuf,
    globs: Vec<Glob>,
    /// Literal names by length in characters.
    literals: Vec<Vec<usize>>,
    /// `*suffix` globs by their suffix reversed; node 0 is the root.
    tree: Vec<Node>,
    complex: Vec<usize>,
}

/// QMimeGlobMatchResult: the best weight and pattern length so far.
#[derive(Default)]
struct Matches {
    weight: u32,
    length: usize,
    best: Vec<Type>,
    all: Vec<Type>,
}

impl Matches {
    fn clear(&mut self) {
        (self.weight, self.length) = (0, 0);
        self.best.clear();
        self.all.clear();
    }

    fn add(&mut self, mime: Type, weight: u32, length: usize) {
        if self.all.contains(&mime) {
            return;
        }
        if weight < self.weight {
            self.all.push(mime);
            return;
        }
        if weight == self.weight && length < self.length {
            return;
        }
        if weight > self.weight || length > self.length {
            self.best.clear();
            self.weight = weight;
            self.length = length;
        }
        if !self.best.contains(&mime) {
            self.best.push(mime);
        }
        self.all.push(mime);
    }
}

struct Database {
    providers: Vec<Provider>,
    names: Vec<String>,
    /// Each type as itself, or as the type a directory lists it an alias of.
    canonical: Vec<Type>,
}

/// Reused across lookups, so a folder's names cost no allocation each.
#[derive(Default)]
struct Scratch {
    lower: Vec<char>,
    typed: Vec<char>,
    found: Matches,
}

pub struct Kinds {
    dirs: Vec<PathBuf>,
    languages: Vec<String>,
    database: OnceCell<Database>,
    labels: RefCell<HashMap<Type, String>>,
    scratch: RefCell<Scratch>,
}

impl Kinds {
    /// `$XDG_DATA_HOME/mime`, then each `$XDG_DATA_DIRS` entry's, as Qt's
    /// QStandardPaths::GenericDataLocation; nothing is read until first use.
    pub fn system() -> Self {
        let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let home = env("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
        let data = env("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let mut dirs = vec![home.join("mime")];
        for dir in data.split(':').filter(|d| !d.is_empty()) {
            let dir = Path::new(dir).join("mime");
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        Self::new(dirs, languages(env))
    }

    pub fn new(dirs: Vec<PathBuf>, languages: Vec<String>) -> Self {
        Kinds {
            dirs,
            languages,
            database: OnceCell::new(),
            labels: RefCell::new(HashMap::new()),
            scratch: RefCell::new(Scratch::default()),
        }
    }

    fn database(&self) -> &Database {
        self.database.get_or_init(|| Database::load(&self.dirs))
    }

    #[cfg(test)]
    pub fn name(&self, mime: Type) -> &str {
        &self.database().names[mime]
    }

    /// The type of a folder entry, by its name alone for files.
    pub fn of(&self, name: &[u8], directory: bool) -> Type {
        let database = self.database();
        if directory {
            return DIRECTORY;
        }
        if name.is_empty() {
            return DEFAULT;
        }
        let mut scratch = self.scratch.borrow_mut();
        let Scratch { lower, typed, found } = &mut *scratch;
        found.clear();
        if name.is_ascii() {
            for provider in &database.providers {
                provider.add_matches(&Lower(name), &Typed(name), found);
            }
        } else {
            typed.clear();
            typed.extend(String::from_utf8_lossy(name).chars());
            lower.clear();
            lower.extend(typed.iter().flat_map(|c| c.to_lowercase()));
            for provider in &database.providers {
                provider.add_matches(&lower[..], &typed[..], found);
            }
        }
        let best = found.best.iter().copied().min_by(|&a, &b| database.names[a].cmp(&database.names[b]));
        database.canonical[best.unwrap_or(DEFAULT)]
    }

    /// QMimeType::comment() for the UI languages, first letter upper-cased;
    /// the type's name when it has no comment. The comments come from the
    /// first directory whose XML for the type has any.
    pub fn label(&self, mime: Type) -> String {
        if let Some(label) = self.labels.borrow().get(&mime) {
            return label.clone();
        }
        let database = self.database();
        let name = &database.names[mime];
        // Each language as written, then its base ("de" for "de_CH").
        let rank = |lang: &str| {
            self.languages.iter().enumerate().find_map(|(i, language)| {
                (language == lang)
                    .then_some(2 * i)
                    .or_else(|| (language.split_once('_').map(|(base, _)| base) == Some(lang)).then_some(2 * i + 1))
            })
        };
        let mut label = None;
        for provider in &database.providers {
            let Ok(xml) = std::fs::read_to_string(provider.xml(name)) else {
                continue;
            };
            let mut comments = Comments(&xml).peekable();
            if comments.peek().is_none() {
                continue;
            }
            let mut best: Option<(usize, &str)> = None;
            for (lang, text) in comments.filter(|(_, text)| !text.is_empty()) {
                if let Some(rank) = rank(lang).filter(|&r| best.is_none_or(|(b, _)| r < b)) {
                    best = Some((rank, text));
                    if rank == 0 {
                        break;
                    }
                }
            }
            label = best.map(|(_, text)| unescape(text));
            break;
        }
        let mut label = label.unwrap_or_else(|| name.clone());
        let mut chars = label.chars();
        if let Some(first) = chars.next() {
            let mut upper = first.to_uppercase();
            if let (Some(single), None) = (upper.next(), upper.next()) {
                label = std::iter::once(single).chain(chars).collect();
            }
        }
        self.labels.borrow_mut().insert(mime, label.clone());
        label
    }
}

impl Database {
    fn load(dirs: &[PathBuf]) -> Self {
        let mut names = vec!["inode/directory".to_string(), "application/octet-stream".to_string()];
        let mut index: HashMap<String, Type> = names.iter().cloned().zip(0..).collect();
        let mut intern = |name: &str| -> Type {
            if let Some(&mime) = index.get(name) {
                return mime;
            }
            names.push(name.to_string());
            index.insert(name.to_string(), names.len() - 1);
            names.len() - 1
        };
        let mut providers = Vec::new();
        let mut aliases: Vec<HashMap<Type, Type>> = Vec::new();
        // Types a higher directory marks __NOGLOBS__: their globs below drop.
        let mut hidden = HashSet::new();
        for dir in dirs {
            let Ok(text) = std::fs::read_to_string(dir.join("globs2")) else {
                continue;
            };
            let mut provider = Provider { dir: dir.clone(), tree: vec![Node::default()], ..Default::default() };
            let lines: Vec<Vec<&str>> =
                text.lines().filter(|l| !l.starts_with('#')).map(|l| l.splitn(4, ':').collect()).collect();
            let flagged = |l: &Vec<&str>| l.len() == 4 && l[3].split(',').any(|f| f == "cs");
            // update-mime-database writes each case-sensitive glob a second
            // time without flags for older readers; mime.cache keeps one.
            let sensitive: HashSet<(&str, &str)> = lines.iter().filter(|l| flagged(l)).map(|l| (l[1], l[2])).collect();
            let mut no_globs = Vec::new();
            for line in &lines {
                let [weight, mime, pattern, ..] = line[..] else {
                    continue;
                };
                let case_sensitive = flagged(line);
                if !case_sensitive && sensitive.contains(&(mime, pattern)) {
                    continue;
                }
                let mime = intern(mime);
                if pattern == "__NOGLOBS__" {
                    no_globs.push(mime);
                    continue;
                }
                if hidden.contains(&mime) {
                    continue;
                }
                let pattern: Vec<char> = if case_sensitive {
                    pattern.chars().collect()
                } else {
                    pattern.chars().flat_map(char::to_lowercase).collect()
                };
                provider.add(Glob { mime, weight: weight.parse().unwrap_or(50), pattern, case_sensitive });
            }
            hidden.extend(no_globs);
            for node in &mut provider.tree {
                node.children.sort_unstable_by_key(|&(c, _)| c);
            }
            let mut listed = HashMap::new();
            for line in std::fs::read_to_string(dir.join("aliases")).unwrap_or_default().lines() {
                if let Some((alias, canonical)) = line.split_once(' ') {
                    listed.entry(intern(alias)).or_insert_with(|| intern(canonical.trim()));
                }
            }
            aliases.push(listed);
            providers.push(provider);
        }
        let canonical =
            (0..names.len()).map(|t| aliases.iter().find_map(|a| a.get(&t).copied()).unwrap_or(t)).collect();
        Database { providers, names, canonical }
    }
}

/// A name's characters by index: an ASCII name's bytes as typed or
/// lowercased on the fly, else its decoded characters.
trait Text {
    fn len(&self) -> usize;
    fn at(&self, i: usize) -> char;

    fn equals(&self, pattern: &[char]) -> bool {
        pattern.len() == self.len() && pattern.iter().enumerate().all(|(i, &c)| c == self.at(i))
    }
}

struct Typed<'a>(&'a [u8]);
struct Lower<'a>(&'a [u8]);

impl Text for Typed<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }
    fn at(&self, i: usize) -> char {
        char::from(self.0[i])
    }
}

impl Text for Lower<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }
    fn at(&self, i: usize) -> char {
        char::from(self.0[i].to_ascii_lowercase())
    }
}

impl Text for [char] {
    fn len(&self) -> usize {
        <[char]>::len(self)
    }
    fn at(&self, i: usize) -> char {
        self[i]
    }
}

fn wild(c: char) -> bool {
    matches!(c, '*' | '?' | '[')
}

impl Provider {
    fn xml(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{}.xml", name.to_lowercase()))
    }

    /// Where mime.cache would file the glob: literal list, suffix tree or
    /// the wildcard list.
    fn add(&mut self, glob: Glob) {
        let at = self.globs.len();
        let pattern = glob.pattern.clone();
        self.globs.push(glob);
        if !pattern.iter().any(|&c| wild(c)) {
            if self.literals.len() <= pattern.len() {
                self.literals.resize_with(pattern.len() + 1, Vec::new);
            }
            self.literals[pattern.len()].push(at);
        } else if pattern[0] == '*' && pattern.len() > 1 && !pattern[1..].iter().any(|&c| wild(c)) {
            let mut node = 0;
            for &c in pattern[1..].iter().rev() {
                node = match self.tree[node].children.iter().find(|(k, _)| *k == c) {
                    Some(&(_, child)) => child,
                    None => {
                        self.tree.push(Node::default());
                        let child = self.tree.len() - 1;
                        self.tree[node].children.push((c, child));
                        child
                    }
                };
            }
            self.tree[node].leaves.push(at);
        } else {
            self.complex.push(at);
        }
    }

    fn add_matches<L: Text + ?Sized, T: Text + ?Sized>(&self, lower: &L, typed: &T, found: &mut Matches) {
        let mut matched = false;
        let literals = |len: usize| self.literals.get(len).map_or(&[][..], |l| &l[..]);
        for &at in literals(lower.len()) {
            let glob = &self.globs[at];
            if !glob.case_sensitive && lower.equals(&glob.pattern) {
                found.add(glob.mime, glob.weight, glob.pattern.len());
                matched = true;
            }
        }
        for &at in literals(typed.len()) {
            let glob = &self.globs[at];
            if glob.case_sensitive && typed.equals(&glob.pattern) {
                found.add(glob.mime, glob.weight, glob.pattern.len());
                matched = true;
            }
        }
        if !matched {
            matched = self.suffix(0, lower, lower.len() - 1, false, found)
                || self.suffix(0, typed, typed.len() - 1, true, found);
        }
        if !matched {
            for &at in &self.complex {
                let glob = &self.globs[at];
                let hit = if glob.case_sensitive {
                    wildcard(&glob.pattern, typed, 0)
                } else {
                    wildcard(&glob.pattern, lower, 0)
                };
                if hit {
                    found.add(glob.mime, glob.weight, glob.pattern.len());
                }
            }
        }
    }

    /// QMimeBinaryProvider::matchSuffixTree: deeper (longer) suffixes first,
    /// a node's own globs only when nothing below matched; never consumes the
    /// name's first character.
    fn suffix<X: Text + ?Sized>(
        &self,
        node: usize,
        name: &X,
        at: usize,
        case_sensitive_check: bool,
        found: &mut Matches,
    ) -> bool {
        let children = &self.tree[node].children;
        let Ok(found_at) = children.binary_search_by_key(&name.at(at), |&(c, _)| c) else {
            return false;
        };
        let child = children[found_at].1;
        if at > 1 && self.suffix(child, name, at - 1, case_sensitive_check, found) {
            return true;
        }
        let mut success = false;
        for &leaf in &self.tree[child].leaves {
            let glob = &self.globs[leaf];
            if case_sensitive_check || !glob.case_sensitive {
                found.add(glob.mime, glob.weight, name.len() - at + 1);
                success = true;
            }
        }
        success
    }
}

/// QRegularExpression::wildcardToRegularExpression's language: `*`, `?` and
/// `[...]` classes (`!` or `^` negating, `a-z` ranges), against `text` from
/// character `from` on.
fn wildcard<X: Text + ?Sized>(pattern: &[char], text: &X, from: usize) -> bool {
    let rest = text.len() - from;
    match pattern.first() {
        None => rest == 0,
        Some('*') => (from..=text.len()).any(|skip| wildcard(&pattern[1..], text, skip)),
        Some('?') => rest > 0 && wildcard(&pattern[1..], text, from + 1),
        Some('[') => {
            let Some(close) = pattern.iter().skip(2).position(|&c| c == ']').map(|p| p + 2) else {
                return rest > 0 && text.at(from) == '[' && wildcard(&pattern[1..], text, from + 1);
            };
            if rest == 0 {
                return false;
            }
            let c = text.at(from);
            let mut class = &pattern[1..close];
            let negate = matches!(class.first(), Some('!' | '^'));
            if negate {
                class = &class[1..];
            }
            let mut hit = false;
            let mut i = 0;
            while i < class.len() {
                if i + 2 < class.len() && class[i + 1] == '-' {
                    hit |= class[i] <= c && c <= class[i + 2];
                    i += 3;
                } else {
                    hit |= class[i] == c;
                    i += 1;
                }
            }
            hit != negate && wildcard(&pattern[close + 1..], text, from + 1)
        }
        Some(&p) => rest > 0 && text.at(from) == p && wildcard(&pattern[1..], text, from + 1),
    }
}

/// `(xml:lang or "", escaped text)` of each `<comment>` in a per-type XML
/// file, read only as far as asked.
struct Comments<'a>(&'a str);

impl<'a> Iterator for Comments<'a> {
    type Item = (&'a str, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let start = self.0.find("<comment")?;
            let rest = &self.0[start + "<comment".len()..];
            let close = rest.find('>')?;
            let (attributes, body) = (&rest[..close], &rest[close + 1..]);
            self.0 = body;
            if !attributes.is_empty() && !attributes.starts_with([' ', '\t', '\n', '\r']) {
                continue;
            }
            let lang = attributes
                .split("xml:lang=")
                .nth(1)
                .and_then(|v| {
                    let quote = v.chars().next()?;
                    v[1..].split(quote).next()
                })
                .unwrap_or("");
            let end = body.find("</comment>")?;
            self.0 = &body[end..];
            return Some((lang, &body[..end]));
        }
    }
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let Some(semi) = rest.find(';') else { break };
        let entity = &rest[1..semi];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// QLocale::uiLanguages() for the comment lookup, as QMimeType::comment()
/// orders it: `LANGUAGE`, else the messages locale; the untranslated comment
/// goes before en_US when listed, else last.
fn languages(env: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let listed = env("LANGUAGE")
        .or_else(|| env("LC_ALL"))
        .or_else(|| env("LC_MESSAGES"))
        .or_else(|| env("LANG"))
        .unwrap_or_default();
    let mut languages = Vec::new();
    for entry in listed.split(':') {
        let tag = entry.split(['.', '@']).next().unwrap_or("");
        if tag.is_empty() || tag == "C" || tag == "POSIX" {
            if !languages.iter().any(|l| l == "en_US") {
                languages.push("en_US".to_string());
            }
            continue;
        }
        if !languages.iter().any(|l| l == tag) {
            languages.push(tag.to_string());
        }
    }
    match languages.iter().position(|l| l == "en_US") {
        Some(at) => languages.insert(at, String::new()),
        None => languages.push(String::new()),
    }
    languages
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (PathBuf, Kinds) {
        let root = std::env::temp_dir().join(format!(
            "surfboard-kinds-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        let (local, system) = (root.join("local"), root.join("system"));
        for (dir, globs) in [
            (&local, "0:text/x-old:__NOGLOBS__\n50:text/x-new:*.old\n50:application/x-extension-html:*.html\n"),
            (
                &system,
                "# comment\n60:application/x-sharedlib:*.so.[0-9]*\n55:application/x-compressed-tar:*.tar.gz\n\
                 50:application/gzip:*.gz\n50:image/jpeg:*.jpg\n50:image/jpeg:*.jpeg\n50:text/x-c++src:*.C:cs\n\
                 50:text/x-c++src:*.C\n50:text/x-csrc:*.c:cs\n50:text/x-csrc:*.c\n50:text/x-makefile:makefile\n\
                 50:text/x-makefile:GNUmakefile:cs\n50:application/x-x509-ca-cert:*.der\n\
                 50:text/x-readme:readme*\n50:text/x-old:*.old\n50:text/html:*.html\n10:text/x-weak:*.jpg\n\
                 50:text/x-env:*.env\n",
            ),
        ] {
            std::fs::create_dir_all(dir.join("image")).unwrap();
            std::fs::create_dir_all(dir.join("inode")).unwrap();
            std::fs::write(dir.join("globs2"), globs).unwrap();
        }
        std::fs::write(
            system.join("image/jpeg.xml"),
            "<?xml version=\"1.0\"?>\n<mime-type xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\" type=\"image/jpeg\">\n\
             <comment>JPEG image</comment>\n<comment xml:lang=\"de\">JPEG-Bild</comment>\n\
             <comment xml:lang=\"en_GB\">JPEG &amp; image</comment>\n<comment xml:lang=\"pt_BR\">Imagem JPEG</comment>\n</mime-type>\n",
        )
        .unwrap();
        std::fs::write(system.join("aliases"), "application/x-x509-ca-cert application/pkix-cert\n").unwrap();
        std::fs::write(system.join("inode/directory.xml"), "<mime-type><comment>folder</comment></mime-type>").unwrap();
        let kinds =
            Kinds::new(vec![local, root.join("missing"), system], vec![String::new(), "en_US".into(), "en".into()]);
        (root, kinds)
    }

    #[test]
    fn matches_like_qt_mime_cache() {
        let (root, kinds) = fixture();
        let of = |name: &str| kinds.name(kinds.of(name.as_bytes(), false)).to_string();
        assert_eq!(of("photo.jpg"), "image/jpeg");
        assert_eq!(of("PHOTO.JPG"), "image/jpeg");
        // The longest suffix wins outright; a heavier wildcard glob loses to it.
        assert_eq!(of("a.tar.gz"), "application/x-compressed-tar");
        assert_eq!(of("a.gz"), "application/gzip");
        assert_eq!(of("libfoo.so.1"), "application/x-sharedlib");
        // Case-sensitive globs match only as typed, their flagless copies
        // in globs2 notwithstanding.
        assert_eq!(of("main.c"), "text/x-csrc");
        assert_eq!(of("main.C"), "text/x-c++src");
        assert_eq!(of("MAIN.C"), "text/x-c++src");
        // The pick resolves as an alias.
        assert_eq!(of("cert.der"), "application/pkix-cert");
        // Literals before suffixes, case-insensitive unless marked.
        assert_eq!(of("Makefile"), "text/x-makefile");
        assert_eq!(of("GNUmakefile"), "text/x-makefile");
        assert_eq!(of("gnumakefile"), "application/octet-stream");
        assert_eq!(of("README.md"), "text/x-readme");
        // A suffix glob never covers the whole name.
        assert_eq!(of(".env"), "application/octet-stream");
        assert_eq!(of("x.env"), "text/x-env");
        // __NOGLOBS__ in a higher directory drops the lower one's globs.
        assert_eq!(of("a.old"), "text/x-new");
        // Equal claims from two directories: the first type by name.
        assert_eq!(of("index.html"), "application/x-extension-html");
        assert_eq!(of("noextension"), "application/octet-stream");
        assert_eq!(kinds.name(kinds.of(b"photo.jpg", true)), "inode/directory");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn labels_follow_the_ui_language() {
        let (root, kinds) = fixture();
        assert_eq!(kinds.label(kinds.of(b"a.jpg", false)), "JPEG image");
        assert_eq!(kinds.label(kinds.of(b"a", true)), "Folder");
        assert_eq!(kinds.label(kinds.of(b"a.gz", false)), "Application/gzip");
        let british = Kinds::new(kinds.dirs.clone(), vec!["en_GB".into(), "en".into(), String::new()]);
        assert_eq!(british.label(british.of(b"a.jpg", false)), "JPEG & image");
        let swiss = Kinds::new(kinds.dirs.clone(), vec!["de_CH".into(), String::new()]);
        assert_eq!(swiss.label(swiss.of(b"a.jpg", false)), "JPEG-Bild");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ui_languages_from_the_environment() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.to_string())
        };
        assert_eq!(languages(env(&[("LANG", "en_US.UTF-8")])), ["", "en_US"]);
        assert_eq!(languages(env(&[("LANG", "de_DE.UTF-8")])), ["de_DE", ""]);
        assert_eq!(languages(env(&[("LANGUAGE", "pt_BR:en_US"), ("LANG", "C")])), ["pt_BR", "", "en_US"]);
        assert_eq!(languages(env(&[("LC_ALL", "C.UTF-8"), ("LANG", "de_DE")])), ["", "en_US"]);
        assert_eq!(languages(env(&[])), ["", "en_US"]);
    }

    #[test]
    fn wildcards() {
        let w = |p: &str, t: &str| wildcard(&p.chars().collect::<Vec<_>>(), &t.chars().collect::<Vec<_>>()[..], 0);
        assert!(w("*.so.[0-9]*", "libx.so.1.2"));
        assert!(!w("*.so.[0-9]*", "libx.so.x"));
        assert!(w("[!a]?", "bc") && !w("[!a]?", "ac"));
        assert!(w("x[", "x[") && w("readme*", "readme"));
    }
}
