# Stacks adapter review — 2026-09-29

A review of the Rust folder adapter (`stacks/folder`, commit de88626) and the
runtime/launcher moved into the dock (`src/stack_runtime.rs`, commit 3a2d2e3),
against the Python they replaced (`git show de88626^:stacks/folder.py`,
`previews.py`, `video_previews.py`; `3a2d2e3^:stacks/launch.py`, `runtime.py`).
The user approved fixing every finding and the code-quality items, with these
decisions:

- TGA and QOI: no previews; their `image` features are dropped.
- ICNS: previewed. Python's `mimetypes` has no `.icns`, so the adapter maps it
  to `image/x-icns` itself (the one deliberate type-table divergence).
- JP2, PCX, SGI and XBM stay icons (Pillow previewed them; accepted).

Scratch evidence (reproducers, probes) lives in the session scratchpad, not
the repository; the numbers below are what was measured there.

## Findings and status

Severity as reported. Status: open, fixed (with where), or measured after.

| # | Finding | Where | Status |
|---|---------|-------|--------|
| 1 | A malformed AVIF spins a worker forever (image 0.25.10 `read_until_ready` never drains dav1d); no `done`, 100% CPU, QML's 30 s timeout flips the stack to Unavailable, every opening | `thumbnail.rs` via `into_decoder` | fixed: `workers.rs` watchdog, image markers in `cache.rs` |
| 2 | SIGTERM ignored for the whole scan (handler installed first) and in `--no-previews` runs; QML waits for the exit before the next run | `main.rs`, `select.rs` | fixed: handler installed in `previews()` |
| 3 | The ">8 MP one at a time" lock covers the decode only; raster, full-size `into_rgba8` copy and reduce run unlocked | `thumbnail.rs` | fixed: turn held decode→reduce, generic reduce |
| 4 | AVIF decodes in `into_decoder`, before the 40 MP check and without the lock | `thumbnail.rs` | fixed: `headers::avif` size first |
| 5 | Cache hit check is signature + IEND only; a corrupt preview is served (blank tile in Qt) and `touch` keeps it forever | `cache.rs` | fixed: `intact_png` walks chunk CRCs |
| 6 | Formats: TGA never sniffed; ICO with RGB PNG entries rejected; JP2/PCX/SGI/XBM unsupported; ICNS unreachable (no image type) | `thumbnail.rs`, `mime.rs` | fixed: ICO PNG entries decoded directly, `.icns` → `image/x-icns`; TGA/QOI dropped; JP2/PCX/SGI/XBM accepted |
| 7 | AVIF `irot`/`imir` ignored; JPEG XMP-only `tiff:Orientation` ignored; no orientation test | `thumbnail.rs` | fixed: `headers` (AVIF `irot`/`imir`, JPEG XMP) |
| 8 | Truncated JPEG falls back to a full-size decode and caches a half-grey preview (Python: icon) | `thumbnail.rs` | fixed: truncation refused, CMYK/YCCK straight to `image` |
| 9 | Every JPEG held twice (file read, then `JpegDecoder::new` copies it for orientation) | `thumbnail.rs` | fixed: orientation from segments |
| 10 | Relative `--cache`/`XDG_CACHE_HOME` gives `file://rel/...` URIs | `main.rs` | fixed: `compat::absolute` on the cache root |
| 11 | `--opt=value` loses non-UTF-8 bytes (lossy split) | `main.rs`, `stack_runtime.rs` | fixed: byte split in both parsers |
| 12 | Standalone `surfboard --stacks` runs `config::load()`, which can migrate and save | `stack_runtime.rs` | fixed: `config::read()` (no migration, no save) |
| 13 | Temporaries not RAII; a panic fails the whole run (exit 101, no `done`); `.preview-*.tmp` never pruned | `cache.rs`, `main.rs` | fixed: `Temporary` guard, `catch_unwind`, stale sweep |
| P1 | Plausible: a worker or FFmpeg recreates a temporary after `abandon()` unlinks it | `cache.rs` | mitigated: stale sweep in `prune` |
| P2 | Plausible: adapter death between fork and `PR_SET_PDEATHSIG` orphans FFmpeg | `video.rs` | fixed: `getppid()` check after `prctl` |
| P3 | Plausible: AVIF sniffed only by the `ftypavif` major brand | `thumbnail.rs` | fixed: `ftyp` compatible brands |
| Q1 | `clippy --all-targets` fails: `from_mode(0)` (deny lint) | `select.rs` test | fixed: `0o000` |
| Q2 | `py_chars` re-validates the rest of the string per character | `compat.rs` | fixed: `utf8_chunks` |
| Q3 | Dead `"failed"` event branch and stale "launcher's preflight" comment | `src/stacks.rs` | fixed: branch removed |
| Q4 | `caseless` unoptimised in dev builds (filter scan 33 ms vs 10 ms) | `Cargo.toml` | fixed: `[profile.dev.package] caseless` |
| Q5 | Docs: memory claim, ICNS claim, Python test command | `docs/stacks-plan.md` | fixed: corrections and a pointer here |
| Q6 | Tests missing: SIGTERM in the scan, orientation, corrupt cache, decode deadline, CLI | tests | fixed but memory (measured, not tested) |

Not fixable here: dav1d starts one thread per core for every AVIF decode (20
here); the `image` crate does not expose its settings.

## Evidence before the fixes

Release build unless noted; medians with ranges.

- Parity (unchanged by the fixes, re-run after): selection output identical to
  Python on Downloads (12 argument sets) and a crafted 62-entry folder; casefold
  identical for all 1,112,064 scalar values; cache hits identical on copies of
  the real cache; fresh previews of 50 each of AVIF, WebP, GIF, PNG, JPEG, JPG
  and MP4: same files and sizes, median difference 0.00–0.38 of 255.
- 1: 2,000 fuzzed mutants of 23 seeds: no panic, one hang (a 623-byte AVIF).
  0 of 240 byte-flipped real AVIFs hung; truncated real AVIFs fail fast.
- 2: 200k-entry tmpfs folder, scan 233 ms. SIGTERM at 50 ms: exit after 181 ms
  (180–186, n=9) with the stale selection printed; Python 5.5 ms. Downloads
  scan 13 ms.
- 3: 8 × 36 MP PNGs, peak RSS (n=5): 4 workers 652 MB (620–680), 1 worker
  259 MB, Python 172 MB.
- 4: one 54 MP AVIF: 314 MB peak, then refused; four: 1.17 GB; Python 31 MB.
- 5: one flipped byte mid-file: Rust `hits:1`, Python `generated:1`; Qt:
  "bad adaptive filter value", null image.
- 8/9: 36 MP, 35.8 MB JPEG: 78 MB peak, 0.26 s; cut to 60%: 253 MB, 0.45 s,
  half-grey preview; Python 33 MB, icon.
- SIGTERM during decode (already fine): 18 ms vs Python 63 ms.
- turbojpeg over 2,884 Downloads JPEGs: all decode except one "Invalid SOS
  parameters for sequential JPEG" (a libjpeg warning), which needs the image
  crate fallback; truncation reports "Premature end of JPEG file".

## Fix plan

1. Workers (new `workers.rs`): the parallel run leaves `main.rs`. A watchdog
   in the result loop gives up when every live worker is past its job's
   deadline (image decode limit; video timeout plus the limit): markers for
   the stuck items, temporaries abandoned, prune, `done`, exit. Jobs run under
   `catch_unwind`: a panicking decoder costs its item, not the run.
2. Signals: the SIGTERM handler is installed when previews start; before that
   the default action ends the scan at once. A cancel is checked before prune
   and `done` too.
3. Cache: temporaries are guards (released on drop); failure markers apply to
   images as well as videos; the hit check walks every chunk's CRC; prune
   also removes `.preview-*.tmp` older than ten minutes.
4. Decoding: container headers are read before decoding (new `headers.rs`):
   AVIF size, brands, `irot`/`imir` from the primary item; JPEG EXIF and XMP
   orientation from its segments, without a second copy; ICO's best entry.
   The large-image lock is held from decode through the reduce, and the box
   reduce reads the decoded buffer directly. JPEG: CMYK/YCCK go straight to the
   `image` crate, a truncated JPEG is refused, other turbojpeg errors keep the
   fallback.
5. Arguments: split `--opt=value` on bytes; the cache root is made absolute.
6. Runtime: a read-only config read for standalone style; the dead branch in
   `src/stacks.rs` goes.
7. Quality items, tests, then the docs (`stacks-plan.md`).

## Progress log

- 2026-09-29: review delivered; fixes approved; this file started.
- 2026-09-29, adapter fixes 1–10, 13, P1, P3 (release build in a scratch
  target dir, measured against the installed pre-fix binary, pkgrel 42):
  - 1: the hang reproducer next to three images: `done` after 10.0 s with
    the three previews, a marker written, the process gone; the next run
    3 ms (the file skipped).
  - 2: SIGTERM 50 ms into the 200k-entry scan: exit after 0.9 ms (0.7–0.9,
    n=9), no selection line. During a decode: 16.5 ms (6.0–22.1), exit 0,
    no temporaries left.
  - 3: 8 × 36 MP PNGs, peak RSS (n=5): 4 workers 141 MB (141.0–141.6;
    before 634–689), 1 worker 118 MB; wall 0.69 s (before 0.42 s: large
    images now take turns), 1 worker 0.65 s (before 0.81 s). Same pixels.
  - 4: 54 MP AVIF refused from its container at 4.3 MB peak (before 314 MB;
    four: 4.4 MB, before 1.17 GB).
  - 8/9: the 36 MP JPEG 41 MB peak (before 78 MB), same pixels; truncated
    to 60%: refused, 27 MB, 0.15 s (before 253 MB, 0.45 s, grey preview).
  - 6/7: synthetic formats against Python: ICO, AVIF orientations 1–8 and
    JPEG XMP orientation now match Python's previews; ICNS previewed; TGA,
    JP2, PCX, SGI and XBM stay icons as decided.
  - Downloads, 50 each of JPG, JPEG, PNG, WebP, GIF, AVIF, MP4 and the
    default opening: all 400 previews pixel-identical to the pre-fix build;
    50 of 50 ICNS files now previewed (217 ms). Selection output still
    identical to Python (15 argument sets).
- 2026-09-29, the rest: 11, 12, P2 and Q1–Q6.
  - New tests: the watchdog (a decode that never returns ends the run and
    is skipped next time), a decoder panic costing only its item, cancel;
    SIGTERM during a 30,000-entry scan (the test fails with the handler
    back at the start of `main`); mid-file cache damage; the stale-temporary
    sweep; JPEG EXIF and XMP orientation through `make`; truncated JPEG;
    ICO with an RGB PNG image; 16-bit reduce against 8-bit; AVIF boxes for
    all eight orientations, brands and truncation; JPEG segments; ICO
    directories; `py_chars` against Python's surrogateescape; the runtime's
    byte-wise `--folder=`, `--check` report and failed start.
  - `cargo test`: 177 dock, 10 + 10 helpers, 45 adapter unit, 5 adapter
    process tests pass. `cargo clippy -p surfboard-stack-folder
    --all-targets`: clean. Dock clippy: no warnings in the changed files
    (43 elsewhere, as before). `surfboard --stacks --check` resolves the
    checkout as before.
  - `Cargo.lock`: `qoi` dropped, `crc32fast` (already built for `png`) now
    a direct dependency.

- 2026-09-29, package release 43 and a live testbed outside the repository,
  `~/dev/surfboard-stack-testbed` (README there): `make.py` builds four
  folders to pin (formats and orientation, a hanging AVIF, eight 36 MP PNGs,
  100,000 entries), `check.py` runs an adapter over them with a throwaway
  cache, `damage-cache.py` damages one cached preview. The hanging AVIF is
  now made on purpose (a valid file whose frame is one AV1 padding OBU), not
  found by fuzzing. `check.py` against this build: every formats/ case as
  expected, the hang ends after 10.0 s with the three other previews and the
  next opening takes 0.0 s, large/ peaks at 139 MB, a SIGTERM during the
  100,000-entry listing ends it in 0.2 ms with nothing sent.
- 2026-09-29: the user verified every testbed check live on package release
  43 (commit 70ee17e): "Everything right as expected".

## Remaining limitations

- A stuck decode still spins one core until the run gives up (10 s after it
  started) and until the process exits right after `done`; the file is then
  skipped for 24 hours. The upstream bug (image 0.25.10 `read_until_ready`)
  is not reported yet.
- Large images now take turns: 8 × 36 MP PNGs take 0.69 s with 4 workers
  instead of 0.42 s (Python: 1.94 s).
- JPEGs whose only defect is a missing end marker are refused as truncated
  (libjpeg-turbo reports both the same way); Pillow's behaviour for them
  was not measured.
- JP2, PCX, SGI, XBM (and now TGA, QOI) keep their icons; dav1d still starts
  a thread per core for each AVIF.

## Follow-up: shared thumbnails and a private cache — 2026-09-30

After the review the user asked about the freedesktop [Thumbnail Managing
Standard](https://specifications.freedesktop.org/thumbnail/latest-single/)
(0.9.0). Decision (user): keep making our own previews, read other programs'
thumbnails read-only for files the adapter cannot preview, never write to
that cache, and make our cache private as the standard asks.

Why not adopt it outright: the standard checks freshness by modification
second and size (our key has the nanosecond, device and inode), has no size
bound (the user's `~/.cache/thumbnails` held about 118,000 files, 5.2 GB),
and KDE's video thumbnails carry their own film strip, where the stack frames
videos itself. Its value is what Dolphin already made: before this change,
5,473 of 9,352 Downloads files had a valid KDE thumbnail, including types the
adapter shows as icons (HEIC, PDF, SVG, fonts, PSD).

- `shared.rs` looks in `$XDG_CACHE_HOME/thumbnails` (else
  `~/.cache/thumbnails`), `large`, then `x-large`, then `xx-large` (`normal`
  would be scaled up). Programs hash different URIs: KIO and GLib escape as
  `QUrl::url()` does (unreserved characters, sub-delims, `:@/` kept; the rest
  `%XX`), Gwenview hashes the raw path. For the 1,110 Downloads names with
  sub-delims, KDE's files matched the QUrl form for 540, Python's form for 10,
  the raw path for 43. Both QUrl and raw forms are tried. A thumbnail counts only if
  `Thumb::URI` names the file, `Thumb::MTime` is its modification second and
  `Thumb::Size`, if present, its size. KIO writes `Thumb::URI` compressed
  (`zTXt`); a first version read only `tEXt` and found 1 of 37 HEIC files.
- Used for files that are not images, videos or folders (PDF, fonts...,
  looked up before any temporary is made), and for images the adapter fails
  on (HEIC, SVG, PSD, JP2, too large, truncated). Videos never: their preview
  follows the video settings and the stack's film strip. TGA and QOI stay
  icons (by name, in the schedule). The thumbnail goes through `make` into our
  cache like any preview: the same edge, filters, PNG and pruning.
- Private cache: the preview folder is created 700 (an existing wider one is
  narrowed on the next opening), temporaries and so the published previews
  600, failure markers 600.

Evidence (release build, Downloads read-only, against the installed release
43):

- Newest 50 per type, previews: HEIC 27 of 27, PDF 50 of 50, SVG 50 of 50,
  TTF 46 of 47, OTF 37 of 37, PSD 6 of 7 (all 0 before); exactly the files an
  independent Python check with the same rules finds.
- All 450 JPG, JPEG, PNG, WebP, GIF, AVIF, MP4 and ICNS previews
  pixel-identical to release 43; the default opening shows 48 previews
  instead of 40.
- Warm openings (n=11): default 16.9 ms (IQR 16.1–17.6) against 15.6 ms
  (14.6–16.1), the difference being the eight new hits; 50 ZIP files, whose
  lookups find nothing, 12.3 ms against 12.6 ms.
- A new cache is 700, its previews 600.
- Tests: the QUrl form against PyQt6's output, the checks (stale, wrong size,
  another URI, x-large standing in, Gwenview's raw form, compressed URI), a
  borrowed PDF made then hit, no temporary when there is nothing to borrow, a
  HEIC scaled to our edge, videos never borrowing, a changed file refused,
  borrowing off, the private modes, TGA and QOI unscheduled. `cargo test`:
  177, 10 + 10, 49 and 5 pass; adapter clippy clean. `md-5` is the one new
  crate (`png` was already built for `image`).
- Testbed: `borrowed/` (a PDF, an SVG, a font, a HEIC) shows icons until
  Dolphin has shown the folder, then the previews; README sections 6 and 7.

Decided with the user afterwards: an image the adapter refuses on purpose
also falls back. Over 40 MP that is a gain; a truncated JPEG shows the
thumbnail Dolphin made of it, if a valid one exists, instead of the icon the
review chose ("still better than a meaningless icon", user, 2026-09-30).
The user tested the fallback live and found it working ("flawlessly").

Limitations: a file no program has thumbnailed stays an icon (the adapter
never runs KDE's thumbnailers); the standard's shared repositories
(`.sh_thumbnails`, for removable media) are not read; `normal` (128 px)
thumbnails are not used.
