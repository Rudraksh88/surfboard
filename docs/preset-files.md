# Presets on disk — storage, import, export

Presets capture the whole user-visible dock contract (`DockSettings`,
config.rs). Each one is a file: the same file you can hand to someone else,
take back, or drop into the folder yourself.

## The store (`src/presets.rs`)

`~/.config/surfboard/presets/*.surfboard.json`, one preset per file, in exactly
the format below — a stored preset and an exported one are the same thing, so
"export" is a re-encode and "import" is a write.

**The directory is the list. There is no index anywhere.** A list in
`config.json` would be a second source of truth: saving would become two writes
(file, then config) with a window where a crash leaves a dangling reference,
and any file added or removed behind our back would need reconciling. Scanning
has neither problem, and makes dropping a file in a working install.

- **Lazy.** Only the Settings window ever asks the store anything — the dock
  itself never reads a preset — so a session that never opens Settings does no
  preset I/O at all.
- **Re-scanned** when the Settings window opens, and from the refresh button in
  the Saved presets header, which is what keeps files changed outside the app
  from going stale. There is no file watcher.
- **Names are not file names.** A preset name may hold anything up to 48
  characters; the file name is a lossy slug of it, with a `-2` suffix when two
  names slug the same, and the authoritative name lives *inside* the file.
  Renaming is therefore a rewrite, and two files claiming one name resolve
  deterministically (first by file name) on scan.
- **Writes are atomic** (temp + same-directory rename), like `config::save`, so
  no scan ever sees half a preset.
- Foreign JSON in the folder is skipped, not adopted: no envelope, not a preset.

`active_preset` stays in `config.json` — a name, not a path. It is never pruned
against the store: resolving it would force a directory scan into every config
load, and a name with no file behind it already reads as factory defaults
wherever the baseline is taken.

### Migration

Before 2026-08-21 presets lived inline in `config.json` (~90% of that file, and
~80% of the settings snapshot pushed on every preview tick). `config::load`
splits any it still finds into the store and rewrites the file without them.
It is idempotent — a name already in the store is skipped — and the inline list
is only cleared for presets that actually reached disk, so an unwritable
directory leaves the old config intact for the next start to retry.

Measured on a real config: 21.3 KB → 2.2 KB on disk, and the Settings snapshot
15.2 KB → 4.7 KB, of which presets are now a few hundred bytes of rows instead
of 12 KB of settings.

### What the page gets

One row per preset — `{ name, saved_ms, version }` — never a preset's settings,
which the page has no use for. `saved_ms` is the file's mtime and `version` the
`app_version` in it, rendered by `frontend/src/lib/preset-label.js` as
"Saved yesterday · v0.1.0" (a weekday inside the last week, a date beyond it).
The active preset's row shows its state instead, because for that one the live
question is whether it still matches.

Plus the baseline: the active preset's settings, cached per session because a
snapshot goes out on every preview tick. That cache has two halves with
different rules — the rows are refreshed by whatever writes the store, while
the baseline re-reads itself whenever `active_preset` changes, since loading a
preset or restoring defaults moves the baseline without touching the store.

## The file format

```json
{
  "surfboard_preset": 1,
  "name": "Golden Gate",
  "app_version": "0.1.0",
  "settings": { "dock_mode": "floating", "layout": { … }, … }
}
```

`settings` is exactly what `SettingsPreset.settings` serializes — no separate
interchange schema to keep in step with the real one. Pretty-printed with a
trailing newline, because this is a file people put in a dotfiles repo and
diff. Suggested name on export: `<Preset name>.surfboard.json`.

**Validation is an envelope question, on purpose** (`src/preset_file.rs`).
Every `DockSettings` field is `#[serde(default)]` and every enum key degrades
to its default instead of failing the parse (`key_string_enum_serde!`), then
`normalize()` clamps every number into range. So a payload written by an older
build, a newer build, or by hand still loads, and a field-by-field schema walk
would only reject files the dock could happily run. `decode` therefore checks:

| Check | Message |
| --- | --- |
| parses as JSON | `That file isn’t valid JSON.` |
| object, with a `surfboard_preset` number | `Not a Surfboard preset file.` |
| version ≤ `FORMAT_VERSION` | `This preset needs a newer version of Surfboard.` |
| `settings` is an object that deserializes | `That preset file is damaged.` |

Bump `FORMAT_VERSION` only for a payload change serde defaults cannot absorb.

## Flows

**Export** — one row's button writes what that preset holds; the Current
baseline row's `Export…` writes the live settings. The live file is labelled
with the active preset's name only while the settings still *are* that preset;
once anything differs it is labelled `Current settings`, so a file called
"Night" is never a different dock than the Night preset beside it.

**Import** — pick file → decode → prompt for a name → append. The prompt is a
`surfboard-dialog` spec (docs/unified-dialog.md, "Preset-import reuse"),
prefilled with `Config::unique_preset_name`: the file's own name if free,
otherwise the first free `Name (2)`, `Name (3)`, … The prompt is shown on
*every* import, not just collisions — it is the one place the user sees what is
arriving and can name it.

`Store::add` writes a new file, and that is all: `active_preset` and the live
settings are untouched, so an import never becomes the baseline the
changed-value dots measure against until it is loaded. A name that is already
taken comes back as a dialog `reject` rather than an overwrite — unlike
`Store::save` (the Save preset button), whose replace-in-place is a deliberate
choice the user makes by typing a name they know, and which reuses that
preset's existing file.

**Delete** asks first — the one destructive action in the Settings window, and
the only thing there that cannot be restored from a baseline. The confirmation
is the same `surfboard-dialog`, fieldless and `destructive`, and nothing is
removed until it comes back accepted.

## File chooser

`src/portal.rs` calls `org.freedesktop.portal.FileChooser` over zbus, so both
file paths in the app (this, and the edit card's "Choose File…") show the
desktop's own chooser. Blocking zbus on a throwaway thread — a chooser sits
open for as long as the user browses — with the outcome delivered over an
async-channel the GTK loop awaits.

Details worth keeping:

- **Subscribe to the Response signal before calling.** The portal may answer
  the instant the method returns; a match rule added afterwards can miss it and
  the thread waits forever. The request path is derived from the connection's
  unique name plus our `handle_token`, and re-derived if the portal hands back
  a different handle (pre-0.9 portals minted their own).
- **No parent window.** gdk4 0.9 exposes no `export_handle`, so there is no
  xdg-foreign token to pass; the chooser opens unparented, exactly as the edit
  card's already does.
- Going through D-Bus rather than `GTK_USE_PORTAL=1` keeps the switch scoped to
  these two calls instead of re-routing every GtkSettings lookup in the dock
  process.

Probe it without a dock:

```sh
cargo run -- --check-portal save Night.surfboard.json   # prints the picked path
cargo run -- --check-portal open
```

## Probing it without a dock

```sh
cargo run -- --check-preset                 # encode the live settings, as Export would
cargo run -- --check-preset FILE            # decode FILE: verdict, resolved name, round trip
cargo run -- --check-preset > /tmp/p.json && cargo run -- --check-preset /tmp/p.json
```

The decode probe reports the exact message the UI would show for a bad file,
the name `unique_preset_name` would prefill the dialog with against the real
on-disk config, and whether a re-encode decodes to the same settings.

## Where results land

The dialog owns the answers that have something to name. Everything else — a
finished export or import, an unreadable file, a payload that is not ours —
goes to one result line in the Presets section, pushed by
`window.__settings.applyPresetNotice` and rendered in the row that holds the
Import button, so a result never re-flows the section. It clears itself after
9s: it reports one action, and a stale line beside the buttons reads as current
state.
