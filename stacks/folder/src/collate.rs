//! Name order for the Name and Kind sorts and for ties in the date sorts:
//! close to Dolphin's (QCollator in numeric mode, case-insensitive) without
//! ICU. Case and accents fold, digit runs compare by value (file2 before
//! file10), and characters group in ICU's order: spaces, then punctuation and
//! symbols (in ICU's root order for the common ones), then digits, then
//! letters. Names that fold equal fall back to lowercase first, then bytes, so
//! the order is total.

use std::cmp::Ordering;

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// One name's sort key, compared lexicographically: each element is a class
/// in the top bits over a code point, or a digit run as its length followed by
/// its digits (leading zeros dropped), so a shorter number sorts first.
pub type Key = Vec<u32>;

const SPACE: u32 = 0;
const OTHER: u32 = 1;
const DIGITS: u32 = 2;
const LETTER: u32 = 3;

fn tag(class: u32, value: u32) -> u32 {
    class << 29 | value
}

/// ICU's root order (as QCollator sorts them) for the punctuation and
/// symbols names use most; other symbols, emoji among them, follow by code
/// point, and currency signs come last.
const PUNCTUATION: &str = "_-–—,;:!¡?¿….·'‘’\"“”«»()[]{}@*/\\&#%•`^°©®+±÷×<=>|~";
const CURRENCY: &str = "$¢£¤¥€₹";

/// PUNCTUATION's places for its ASCII characters, u8::MAX for the rest.
const ASCII_RANK: [u8; 128] = {
    let bytes = PUNCTUATION.as_bytes();
    let mut table = [u8::MAX; 128];
    let (mut i, mut index) = (0, 0);
    while i < bytes.len() {
        if bytes[i] & 0xC0 != 0x80 {
            if bytes[i] < 0x80 {
                table[bytes[i] as usize] = index;
            }
            index += 1;
        }
        i += 1;
    }
    table
};

fn other(c: char) -> u32 {
    if c.is_ascii() && ASCII_RANK[c as usize] != u8::MAX {
        ASCII_RANK[c as usize] as u32
    } else if let Some(at) = (!c.is_ascii()).then(|| PUNCTUATION.chars().position(|p| p == c)).flatten() {
        at as u32
    } else if let Some(at) = CURRENCY.chars().position(|p| p == c) {
        0x120000 + at as u32
    } else {
        0x100 + c as u32
    }
}

pub fn key(name: &[u8]) -> Key {
    let mut key = Vec::new();
    push_key(name, &mut Vec::new(), &mut key);
    key
}

/// Append `name`'s key to `key`; `chars` is scratch space for names that
/// are not ASCII.
pub fn push_key(name: &[u8], chars: &mut Vec<char>, key: &mut Vec<u32>) {
    if name.is_ascii() {
        key.extend(Elements::new(name));
    } else {
        fold(name, chars);
        key.extend(Elements::new(&chars[..]));
    }
}

/// `name`'s order against a built key, generating `name`'s elements only
/// up to the first difference: against a folder's first few, most names
/// lose on their first character.
pub fn cmp_with(name: &[u8], key: &[u32]) -> Ordering {
    if name.is_ascii() {
        Elements::new(name).cmp(key.iter().copied())
    } else {
        let mut chars = Vec::new();
        fold(name, &mut chars);
        Elements::new(&chars[..]).cmp(key.iter().copied())
    }
}

/// Case-folded, decomposed and stripped of combining marks.
fn fold(name: &[u8], chars: &mut Vec<char>) {
    chars.clear();
    let folded = caseless::default_case_fold_str(&String::from_utf8_lossy(name));
    chars.extend(folded.nfd().filter(|&c| !is_combining_mark(c)));
}

/// A key's elements from an ASCII name's bytes or a folded name's chars.
struct Elements<'a, T> {
    text: &'a [T],
    at: usize,
    digits: std::ops::Range<usize>,
}

impl<'a, T: Copy + Into<char>> Elements<'a, T> {
    fn new(text: &'a [T]) -> Self {
        Elements { text, at: 0, digits: 0..0 }
    }

    fn char(&self, i: usize) -> char {
        self.text[i].into().to_ascii_lowercase()
    }
}

impl<T: Copy + Into<char>> Iterator for Elements<'_, T> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        if let Some(i) = self.digits.next() {
            return Some(tag(DIGITS, self.char(i) as u32 - '0' as u32));
        }
        if self.at == self.text.len() {
            return None;
        }
        let c = self.char(self.at);
        if c.is_ascii_digit() {
            let start = self.at;
            while self.at < self.text.len() && self.char(self.at).is_ascii_digit() {
                self.at += 1;
            }
            let first = (start..self.at).find(|&i| self.char(i) != '0').unwrap_or(self.at);
            self.digits = first..self.at;
            return Some(tag(DIGITS, (self.at - first) as u32));
        }
        self.at += 1;
        Some(if c.is_whitespace() {
            tag(SPACE, c as u32)
        } else if c.is_alphanumeric() {
            tag(LETTER, c as u32)
        } else {
            tag(OTHER, other(c))
        })
    }
}

/// Lowercase before uppercase, as ICU's tertiary level, then the raw bytes.
pub fn tiebreak(a: &[u8], b: &[u8]) -> Ordering {
    let swap = |&byte: &u8| {
        if byte.is_ascii_alphabetic() {
            byte ^ 0x20
        } else {
            byte
        }
    };
    a.iter().map(swap).cmp(b.iter().map(swap)).then_with(|| a.cmp(b))
}

/// Two names in this order, building their keys on the spot (for ties).
pub fn cmp(a: &[u8], b: &[u8]) -> Ordering {
    key(a).cmp(&key(b)).then_with(|| tiebreak(a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(names: &[&str]) -> Vec<String> {
        let mut names: Vec<&str> = names.to_vec();
        names.sort_by(|a, b| cmp(a.as_bytes(), b.as_bytes()));
        names.into_iter().map(String::from).collect()
    }

    #[test]
    fn numbers_by_value_and_case_folded() {
        assert_eq!(
            sorted(&[
                "images (10).jpeg",
                "Images (2).jpeg",
                "images (1).jpeg",
                "file10",
                "File2",
                "file02",
                "apple",
                "Zebra"
            ]),
            ["apple", "file02", "File2", "file10", "images (1).jpeg", "Images (2).jpeg", "images (10).jpeg", "Zebra"]
        );
        // A longer number is larger whatever its digits; zero is the empty run.
        assert_eq!(sorted(&["a9", "a10", "a0", "a", "a00"]), ["a", "a0", "a00", "a9", "a10"]);
        assert_eq!(sorted(&["v1.10", "v1.9", "v1.9.1"]), ["v1.9", "v1.9.1", "v1.10"]);
    }

    #[test]
    fn accents_fold_and_classes_follow_icu() {
        assert_eq!(sorted(&["zeta", "Étude", "eclair", "etude"]), ["eclair", "etude", "Étude", "zeta"]);
        assert_eq!(sorted(&["Straße", "strasse2", "strasse"]), ["strasse", "Straße", "strasse2"]);
        // Spaces, then punctuation and symbols (emoji too), then digits, then letters.
        assert_eq!(
            sorted(&["b", "1b", "(1) b", " b", "💬 b", "_b", "$b", "-b", ".b"]),
            [" b", "_b", "-b", ".b", "(1) b", "💬 b", "$b", "1b", "b"]
        );
    }

    #[test]
    fn streamed_comparison_matches_built_keys() {
        let names = ["", "a", "a1", "a01", "a10", "A2", "b", "_x", "x y", "日本語", "Étude", "1", "001", "z9z", "z10"];
        for a in names {
            for b in names {
                assert_eq!(
                    cmp_with(a.as_bytes(), &key(b.as_bytes())),
                    key(a.as_bytes()).cmp(&key(b.as_bytes())),
                    "{a} {b}"
                );
            }
        }
    }

    #[test]
    fn ties_are_total_lowercase_first() {
        assert_eq!(sorted(&["Foo", "foo", "FOO", "fOo"]), ["foo", "fOo", "Foo", "FOO"]);
        assert_eq!(cmp(b"same", b"same"), Ordering::Equal);
        // Invalid UTF-8 still orders, by its bytes in the end.
        assert_eq!(cmp(b"caf\xe9", b"caf\xe8"), Ordering::Greater);
    }
}
