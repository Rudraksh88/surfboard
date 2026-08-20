# Preset import / export

Presets already capture the whole user-visible dock contract (`DockSettings`,
config.rs). This makes one of them a file you can hand to someone else, and
takes one back.

## The file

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

`Config::add_preset` appends and re-sorts, and that is all: `active_preset` and
the live settings are untouched, so an import never becomes the baseline the
changed-value dots measure against until it is loaded. A name that is already
taken comes back as a dialog `reject` rather than an overwrite — unlike
`save_preset`, whose replace-in-place is a deliberate choice the user makes by
typing an existing name.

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
