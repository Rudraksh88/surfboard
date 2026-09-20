# Working on Surfboard

Read ROADMAP.md and the relevant subsystem notes before editing. For stacks,
docs/stacks-plan.md is the current scope, superseding the discarded full-folder
implementation. Start from bounded, real-folder behavior; do not rebuild the old
provider/indexer architecture or accumulate isolated probes.

- Keep src/main.rs and frontend/src/App.svelte changes to thin adapters.
- Keep file enumeration/decoding off the UI thread; cap selection at 50 and cache
  usage across folders. Use item identity and request generations, never row indices
  for asynchronous actions. Cancel superseded work.
- Share new surface geometry/styling. Read docs/tooltip-fade-blur.md and reuse the
  established arrow equations. Alpha blur must not include soft-shadow pixels.
- Preserve verified dock rendering. Read docs/high-refresh-rendering.md before
  touching dock zoom, raster caches or animation paths.
- Aim for focused modules of a few hundred lines; review responsibilities around
  500 lines. Do not add general plugin infrastructure before stacks are usable.
- Test sorting/cache/state logic and use disposable folders for mutations. Use
  real Downloads read-only for large-folder evidence. Native focus/menu/drag/blur
  require actual Wayland validation; builds alone do not establish acceptance.
- Run the relevant checks for changed code. If Rust/frontend changes, run cargo
  test/build or frontend npm test/build. Documentation-only edits need link and
  whitespace review. Log measured evidence and remaining limitations honestly.
