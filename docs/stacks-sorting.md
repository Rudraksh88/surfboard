# Stacks sorting

Added 2026-10-21: **Sort by** in a pinned folder's menu, as macOS's Dock
offers it: Name, Date Added, Date Modified, Date Created and Kind. It is set
per pin and applies to both Fan and Grid. Until now every folder showed Date
Modified ([product contract](stacks-plan.md#product-contract)), and that stays
the default.

Status: done. Package release 46, verified live by the user on 2026-10-21.

## Decisions (user, 2026-10-21)

1. **Date Added** has no Linux timestamp. It is derived from the `stat`: the
   birth time, unless the entry's status changed after its last write
   (ctime > mtime), in which case that change. Chosen over birth time alone,
   change time alone, and an arrival ledger. The ledger would be the
   persistent arrival-history database the plan rules out.
2. **Default:** Date Modified, for existing pins (they store no sort) and for
   new ones. Settings → Stacks → New folders gains **Sorted by** under Opens
   as. Like the view, its value is stored on a pin when the folder is pinned.
3. **Name:** natural and Dolphin-like: case- and accent-insensitive, numbers
   by value (`file2` before `file10`). No new crate: `unicode-normalization`
   was already in the lockfile through `caseless`.
4. **Menu:** an inline Sort by section first, a separator, then View as and
   Maximum items, as macOS orders it.
5. **Kind** (proposed; the user did not object): by the kind label the Grid
   shows, so the order matches the words on screen. Folders are "Folder" among
   the kinds, as on macOS. Ties go by name.

Dates sort newest first; Name and Kind A to Z. Every tie falls back to name
order, so the order is total.

## Evidence for Date Added (Downloads, read-only)

10,126 visible entries on ext4, all with a birth time. The top 50 are
identical under modification, birth and change time, because a browser
download gets all three at once. The lists first differ at rank 76 (birth vs
modified) and rank 358 (change vs modified):

| entry | modified | birth | change | why |
|---|---|---|---|---|
| `Telegram Desktop/` | #76 | #10,126 | #76 | made Feb 2025; Telegram saved into it on 10-19, which moves a folder's mtime and ctime |
| `Serenity.jpg` and ~20 wallpapers | #10,124 | #950 | #951 | arrived 2026-09-24 still carrying 2011 mtimes |
| 81 `wallhaven-*.jpg` | ~#3,420 | ~#3,430 | ~#3,280 | born and modified 08-16, ctime 08-18 05:25, no xattrs: probably moved or renamed |

Rules for the candidates:

| event | birth | change | chosen rule |
|---|---|---|---|
| download, copy, extraction | ✓ | ✓ | ✓ |
| move within the filesystem | ✗ keeps its old birth | ✓ | ✓ |
| edit in place | ✓ | ✗ jumps to the front | ✓ |
| folder receives a file | ✓ | ✗ jumps | ✓ |
| rename in place, chmod, Dolphin tags (xattrs) | ✓ | ✗ | ✗ |
| atomic save (a new inode) | jumps under all three | | |

On Downloads the chosen rule orders exactly like birth time through rank 333.
None of the rules costs a syscall: the adapter's `statx` already asks for
`STATX_ALL` (strace: 10,131 calls before and after).

## How it works

- **Adapter** (`stacks/folder/`): `--sort name|added|modified|created|kind`,
  `modified` by default.
  - `select.rs`: the selection is a bounded heap of `limit` entries. Each new
    entry is compared with the current last one only. Its name key is built
    only if it gets in: 333 of 10,135 entries on Downloads in directory order
    for Name, and 320 for Date Modified. The comparison streams the name's key and stops at the first
    difference, so against a folder's first few most names lose on their first
    character. Paths are joined only for the selection.
  - Entries are stat'ed relative to the open folder (`DirEntry::metadata`),
    so the kernel no longer walks the whole path per entry. Only a symlink
    still gets the full-path `stat` that follows it, so the existing
    semantics hold.
  - `collate.rs`: the key is classes in ICU's order (spaces, punctuation and
    symbols, digits, letters), with ICU's root order for common punctuation
    (``_ - , ; : ! ? . ' " ( ) [ ] { } @ * / \ & # % ` ^ + < = > | ~``, other
    symbols and emoji by code point, currency last). A digit run counts by
    value: its length first, then its digits, without leading zeros. Names
    are case-folded and stripped of accents (NFD minus combining marks), and
    ASCII names take a copy-free path. Ties are broken lowercase-first (ICU's
    tertiary level), then by bytes.
  - `kinds.rs`: QMimeDatabase's `MatchExtension` lookup and the type's comment,
    first letter upper-cased, as `MimeIcons::description` shows it. It reads
    `globs2` and the per-type XML of each mime directory (`$XDG_DATA_HOME`
    first, then `$XDG_DATA_DIRS`) and walks the globs the way Qt's binary
    provider walks `mime.cache`:
    - literal names first, then the reversed suffix tree (deepest suffix
      first; the lowercased name, then the name as typed for
      case-sensitive globs; never the name's first character), then the
      wildcard globs;
    - best weight, then the longest pattern, then the first type by name,
      then alias resolution;
    - a type a higher directory marks `__NOGLOBS__` loses its lower globs,
      and the flagless copy `update-mime-database` writes of each
      case-sensitive glob is dropped.

    The comment comes from the first directory whose XML for the type has any,
    in Qt's language order (`LANGUAGE`, else `LC_ALL`/`LC_MESSAGES`/`LANG`;
    untranslated before `en_US`), and the scan stops once the
    highest-priority language is found. Nothing is read unless the sort is
    Kind.
- **Host:** `stack_settings::Sort` (lenient: an unknown value reads as Date
  Modified), `Change::Sort`, `"sort"` in the open message.
  `PinDefaults.sort` and its patch field are in `config/stacks.rs`;
  `pinning::with_defaults` stores view and sort on a new folder pin when
  either differs from the default. The standalone launcher takes `--sort`
  (`SURFBOARD_STACK_SORT`).
- **Helper:** `shell.qml` validates `message.sort`; `FolderSource.qml` passes
  `--sort`, so the Grid's type-to-filter keeps the pin's sort for its
  matches. Nothing in the UI assumed newest first: rows match by identity,
  the Fan puts the first item nearest the dock, the Grid is row-major.
- **Dock page:** `folder-menu.js` (`SORTS`, `folder:sort:*`, `sameFolderState`
  compares the sort). As with every per-pin preference, a change closes an
  open stack, so the new order shows on the next opening.
- **Settings:** a Sorted by pop-up in New folders (`SORT_OPTIONS` reuses the
  menu's list).

## Measurements

Downloads (10,135 entries including folders, ext4, warm cache), selection
only (`--limit 50 --no-previews`), 80 runs interleaved round-robin,
medians of the adapter's own `elapsed_ms`:

| binary / sort | selection | user | sys |
|---|---|---|---|
| package release 45 (Date Modified) | 15.1 ms | 4.0 ms | 12.0 ms |
| Date Modified | 11.9 ms | 2.1 ms | 10.2 ms |
| Name | 12.1 ms | 3.0 ms | 9.9 ms |
| Kind | 14.3 ms | 5.9 ms | 10.0 ms |

An earlier round gave Date Added 12.3 ms and Date Created about the same as
Date Modified. Before the bounded heap, the first versions measured Name at
+6 ms and Kind at +14 ms over release 45. Kind's remaining cost: loading the
globs about 0.8 ms, 94 per-type XML reads about 1 ms, lookups about 1.2 ms.

Parity, with scratch tools that link the real QMimeDatabase and QCollator
(not kept):

- **Kind vs the Grid's label** (`mimeTypeForFile(..., MatchExtension)` plus
  the comment): 0 differences in 10,135 Downloads names. Also 0 in 6,207
  synthetic names, built from every glob in both mime directories as written,
  upper-cased, capitalized, prefixed and suffixed.
- **Name vs QCollator** (numeric, case-insensitive) on Downloads: 10,130 of
  10,135 names in the same position. The rest are pairs QCollator calls equal
  (`demo`/`Demo`, `001`/`1`, `icon`/`Icon`) and leaves in input order.

Tests: the adapter's unit tests cover the ICU class order, numbers, accents
and ties, streamed against built keys. Kind's are against a fixture mime
tree: literal, suffix and wildcard globs, case-sensitive copies,
`__NOGLOBS__`, aliases and language fallback. Dates are checked on a
disposable folder (a move counts as arrival, an edit does not, an extraction
with an old mtime arrives now), and a bounded selection must equal a full
sort for all five sorts at limits 1, 2, 7 and 50. The host tests cover
lenient reading, `Change::Sort`, new-pin defaults, the patch and the
launcher's `--sort`. The frontend tests cover the menu order, the checked
item, the commands and `sameFolderState`; `SourceTest` checks that
`--sort` reaches the adapter.

In the headless rig, real Grids opened on Downloads by Name (`_ (1).jpeg`,
`_ (2)` … `_ (12)`, numeric), Kind ("7-zip archive" first, by name within)
and Date Added (runs `sort-grid-{name,kind,added}-1`).

## Limitations

- Date Added is an approximation. A rename in place, chmod, a Dolphin tag or
  any other xattr write, or a new hard link counts as an arrival. An atomic
  save (a new inode) counts under every date sort. A move followed by an edit
  forgets the move. Without birth times (some network and FUSE filesystems),
  Date Created is the modification time, and Date Added is the change time
  when it follows the last write, else the modification time.
- Kind matches by name only, like the Grid's label; nothing sniffs content.
- Name order approximates ICU. Scripts other than Latin sort by code point
  within letters. Uncommon punctuation sorts by code point after the listed
  ones. Collator ties are broken where QCollator leaves them in input order.

## Direction — 2026-10-23

Asked by the user after the desktop-apps slices: Sort by had no order to
choose. Each folder now has its sort's two directions under Sort by in its
menu. Package release 58, verified live by the user on 2026-10-23.

**Decisions (user, 2026-10-23):** the directions are named for what they give
("Newest First" / "Oldest First" for the dates, "A to Z" / "Z to A" for Name and
Kind), since a date sort's natural order, newest first, would read as
"Descending"; changing Sort by starts the new sort in its natural direction
(picking the same sort again keeps it); no default direction in Settings →
Stacks → New folders.

**How it works:** the pin's stack settings keep `reversed`, written only when
set; anything but `true` reads as the natural order. The open message carries
it, `FolderSource` passes `--reverse`, and the adapter's selection turns its
whole total order round, ties included: the bounded heap keeps the first
`limit` entries of the reversed order, so a reversed Fan shows the oldest
files, not the newest ones upside down. `select_with` takes the flag; `select`
stays the natural order for the tests.

**Evidence:** the bounded-equals-full test now also checks every sort
reversed at limits 1, 2, 7 and 50 against the reversed full sort. Rig
(`stackpin/` `RIG_SCENARIO=order`, run `so-1`): a Grid by Name reversed read
f.txt to a.txt; a Fan on Downloads by Date Modified reversed showed the eight
oldest files in `ls -tr` order. Tests: the settings' reset and storage
(`a_reversed_order_lasts_until_the_sort_changes`), the menu's labels, checks
and dispatch, the retained tile's state.

**Cost** (asked by the user): none measurable. Release builds of the commit
before (`eb6d0a5`) and of this change, natural and `--reverse`, 60
interleaved rounds, medians of `elapsed_ms` with interquartile ranges,
`--limit 50 --no-previews`:

| folder / sort | before | natural | reversed |
|---|---|---|---|
| Downloads (10,265 entries), Date Modified | 13.04 ms (12.2–14.1) | 11.82 (11.0–13.6) | 11.70 (10.5–13.5) |
| Downloads, Name | 12.54 (11.0–14.3) | 12.41 (11.1–14.7) | 12.48 (10.6–14.5) |
| Downloads, Kind | 15.71 (14.4–17.3) | 15.70 (14.7–17.8) | 15.77 (14.8–17.9) |
| `/usr/share/applications`, Date Modified | 1.65 (1.58–1.83) | 1.66 (1.52–1.74) | 1.53 (1.45–1.63) |
| same, Name | 3.25 (3.05–3.39) | 3.21 (2.92–3.51) | 3.17 (3.00–3.41) |
| same, Kind | 4.58 (4.24–4.93) | 4.79 (4.40–5.07) | 4.71 (3.98–5.00) |

Every difference sits inside overlapping interquartile ranges; the Downloads
Date Modified gap is disk noise on a large folder (ranges about 2 ms wide).
As built: one predictable branch per comparison, the same 50-entry heap
either way, the same skipped name keys for entries that cannot make the cut,
and no extra reads.
