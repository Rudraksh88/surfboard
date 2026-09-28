# Bounded video thumbnails — 2026-09-23

Video previews now use a short-lived FFmpeg worker and the existing shared
preview cache. Fan and Grid share a filmstrip surface: opaque black side rails
with 30%-white translucent sprockets, an aspect-fitted picture and the accepted
shadow. The user accepted this final rail/sprocket styling after the original
dark-rail/transparent-hole implementation; see the
[appearance checkpoint](stacks-plan.md#video-review-follow-up--2026-09-23).
Photo frame styling and Fan pills are unchanged. The user verified and accepted
the feature on 2026-09-23; dedicated Grid polish comes later.

## Extraction and bounds

- Only selected `video/*` records are eligible, within the existing 50-item
  selection cap. Names and icons arrive before previews; photos are processed
  before videos. No folder-wide decoding or resident player is introduced.
- Files **over 500,000,000 bytes** retain their MIME icon. The adapter checks
  selection size, and the cache checks current size before any lookup or decode.
  Exactly 500 MB is eligible. An oversized file cannot reuse an old preview.
  Since 2026-09-28 the limit (default 500 MB, or none) and video previews
  themselves are settings: [stacks settings](stacks-settings.md).
- `stacks/video_previews.py` probes the first actual video stream, excluding
  attached cover art. It requests a keyframe near 10% of the duration, capped
  at 30 seconds; unknown duration uses the beginning. Input fast seek,
  keyframe-only decoding and passthrough output timestamps avoid decoding a
  full GOP just to reach an exact timestamp. The chosen frame may precede the
  requested time or contain an intro/title card.
- Probe and decode share a four-second deadline. Video processing stops at
  twenty seconds from the start of preview processing, including time spent
  on photos; each video's deadline is clipped to the remaining budget. This
  is not a hard total opening-time guarantee for image decoding or filesystem IO.
- One decoder runs at a time per adapter, using one decode/filter thread and
  software decoding. Probe limits are 4 MiB / two seconds of analysis; streams
  reporting more than 40 million pixels are rejected. These bound ordinary
  work but are not an OS-enforced memory limit.
- Commands use argument arrays and local-file protocols. Superseding or closing
  the request terminates the adapter, kills/reaps its active child and removes
  the temporary preview. Existing generation and item-identity checks apply.
- Autorotation and square-pixel scaling preserve display aspect. One 256px-edge
  PNG is published atomically after validating source identity again. Images
  and videos share the existing 64-entry / 32 MiB cache across folders; video
  cache keys have their own version. Cache hits spawn no decoder.
- Failed video extraction writes a `.skip` marker with the same signature/key
  as the preview. Markers have a separate 256-entry bound (`markers` constructor
  argument), pruned oldest-first by mtime. They consume neither the preview
  entry limit nor its byte budget, so failed videos cannot evict real previews.
  Markers expire after 24 hours and do not refresh their expiry on hits. Changed files
  are retried immediately. A failure with a shortened end-of-batch timeout is
  not remembered, so the next opening can try a full deadline. Cancellation
  also writes no marker. Installing tools works on the next opening: availability
  is checked once per adapter when needed, and missing tools write no markers.
  Already cached PNGs can still be used without those tools.
- Missing tools, unsupported/corrupt media and timed-out extraction retain icons.
  FFmpeg and ffprobe are optional runtime dependencies, verified here with
  FFmpeg 8.1.2 (`scale` must support `reset_sar`). HDR tone mapping and older
  FFmpeg compatibility are not established by this pass.

## Why FFmpeg rather than thumbfast/mpv

[thumbfast](https://github.com/po5/thumbfast) is an mpv seekbar-thumbnail script.
Its [worker setup](https://github.com/po5/thumbfast/blob/master/thumbfast.lua)
uses another mpv instance, fast seeking and reduced decoder work, then reuses
the open video for subsequent seek requests. Folder stacks need one static
frame from each of several different files. We adopted the fast-seek principle
and compared a one-shot mpv worker using similar settings with tuned FFmpeg.
We did **not** benchmark the full Lua plugin or its resident seekbar workload.

Four local Downloads clips, three repetitions per backend, alternating order;
FFmpeg 8.1.2 and mpv 0.41.0. Both paths include ffprobe and produce one validated
256px-edge PNG. Wall time covers probe/extraction; CPU and peak RSS from
`/usr/bin/time` also include the small Python wrapper. Peak RSS is the reported
process high-water mark, not aggregate simultaneous memory. Values are medians.
The OS file cache was not flushed; these are uncached *preview generation*
measurements, not cold-storage throughput.

| Clip | FFmpeg wall / CPU | mpv wall / CPU | FFmpeg peak RSS | mpv peak RSS |
| --- | ---: | ---: | ---: | ---: |
| Screen recording, 97.5 MB | 157 / 160 ms | 158 / 210 ms | 83.4 MiB | 116.0 MiB |
| 4K landscape, 26.6 MB | 238 / 250 ms | 237 / 330 ms | 94.9 MiB | 167.2 MiB |
| Portrait, 7.7 MB | 163 / 170 ms | 156 / 210 ms | 68.9 MiB | 99.2 MiB |
| Short slide, 0.83 MB | 173 / 180 ms | 225 / 280 ms | 76.7 MiB | 166.5 MiB |

FFmpeg used about 19–36% less CPU time and 28–54% less peak RSS with comparable
or better wall time on these samples. This supports choosing FFmpeg here; it
does not establish the fastest backend for every codec or hardware decoder.
An earlier accurate-seek FFmpeg variant did more work and lost to mpv, which
is why the keyframe/passthrough settings matter. No hardware decode was tested.
Raw results and disposable comparison scripts are under ignored
`build/video-preview-review/` (`keyframe-benchmark.json`).

## Validation

- Python: 14 tests passed. Video coverage includes the exact size boundary,
  source replacement/growth, shared eviction, missing tools, corrupt media,
  probe dimension rejection, photo priority, batch deadline, timeout reaping,
  adapter cancellation/temporary cleanup, real extraction, rotation and cache
  hits without subprocesses. Existing selection and image tests still pass.
- Native module/shader release build and CTest: 4/4 passed.
- GPU `tst_ThumbnailSurface.qml`: 10 passed, including setup/cleanup. Existing
  photo coverage cases and the new picture/rail/transparent-hole case pass.
- `InteractionTest.qml` and `SourceTest.qml`: PASS under local Quickshell.
  The latter checks replacement requests and stale-generation rejection.
- Live Wayland Fan and Grid launches using a disposable eight-item mixed
  fixture exited through the terminal frame. Six previews were generated on
  the first run and reused on the second; corrupt and oversized files stayed
  as icons. Captures `build/video-preview-review/{fan,grid}.png` show content
  only, without compositor blur. Pills and photo styling remain unchanged.
- Downloads read-only, `.mp4` query, eight selected from 9,034 entries: empty
  preview cache generated eight in **1,257.58 ms**; reopening returned eight
  hits and zero generated in **33.47 ms**. Selection was approximately 20 ms.
  These are adapter timings, not click-to-visible latency or animation FPS.
  Evidence: `build/video-preview-review/downloads-{cold,warm}.jsonl`.

```sh
python3 -m unittest discover -s stacks -p 'test_*.py'
ctest --test-dir build/stacks-native --output-on-failure
QML_IMPORT_PATH="$PWD/build/stacks-native" /usr/lib/qt6/bin/qmltestrunner \
  -input stacks/ui/tests/tst_ThumbnailSurface.qml
bash scripts/stacks-run.sh --folder "$PWD/build/video-preview-review/fixture" --view fan
```

See the [current scope](stacks-plan.md) and
[accepted photo coverage/shadow treatment](stacks-thumbnail-coverage.md).

## Review follow-up — 2026-09-23

The user's independent handoff was written during implementation. Findings were
handled after committing the user-verified feature as `d1364a6`:

1. **Repeated failures:** added the negative cache and tool check described
   above. Regression coverage uses disposable TypeScript `.ts` input (classified
   as video by Python), repeated openings, changed signatures, expiry, shared
   eviction and shortened budgets. Missing either tool is checked once across
   three video candidates; photos still work and the next opening recovers
   after tools become available. Existing timeout and cancellation tests pass.
2. **Optional dependency:** `packaging/PKGBUILD` now lists `ffmpeg` (including
   ffprobe) in `optdepends`; plan/runtime notes also record it. Shell syntax and
   `makepkg --printsrcinfo` pass. Packaging the standalone stack itself remains
   part of dock integration; this does not claim a full installed-stack test.
3. **Batch evidence:** measured the first and second adapter openings of the
   newest 50 Downloads `.mp4` matches with an empty preview cache. All 50
   generated in 7,440.22 ms, then all 50 hit in 9.22 ms. Selection was 13.34 ms
   on the first opening. Per-file times including cache publication were
   99.82–295.26 ms (median 127.27 ms). Inputs were 46 H.264 and four HEVC;
   the slowest was 3840×2160 H.264. HEVC ranged from 99.82 to 113.29 ms, with
   dimensions up to 2160×2880, not a representative 4K HEVC phone sample.
   All sources were read-only and eligible by size. No OS cache flush was
   performed; second-opening timing is a single observation. Raw per-file
   results/codec metadata and events are under
   `build/video-preview-review/batch-review/{report.json,first.jsonl,second.jsonl}`.
   The twenty-second wall budget begins before photos, with sequential videos.
   A pathological opening can spend it on about five full four-second attempts
   and produce fewer or no previews. Cached successes and failure markers let
   subsequent openings advance to later files while entries remain cached.
   The measured sample did not exhaust the budget; deterministic tests cover
   exhaustion. No timeout increase is justified by these results.
4. **Open output file:** PNG saving now happens after closing Pillow's input
   image, retaining atomic publication and one temporary file.
5. **Shadow through holes:** real-video Fan compositor capture saved as
   `build/video-preview-review/fan-compositor.png` (four read-only source links,
   four cache hits, clean terminal-frame dismissal). Rails remain opaque and
   holes can contain the rail's shadow. The user accepted the live feature;
   this capture makes that treatment reviewable without changing any values.
6. **Settings:** the plan explicitly distinguishes photo width/color/radius
   from fixed video-filmstrip geometry. Video styling needs a separate settings
   decision; the eventual shadow bypass applies to both media types.
7. **Minor appearance/fixture:** preserve the accepted 2.8×3.2px sprockets;
   wider-than-tall holes remain a cosmetic option, not a correctness fix.
   `InteractionTest.qml` now uses `text/plain` and a file icon for file rows.

Follow-up validation: **18 Python tests pass**, QML interaction check PASS.
The shader and production QML appearance did not change, so the already-passing
GPU/native suite was not repeated. The user subsequently verified directory
icons are correct; no icon fix is needed. A Fan video-thumbnail on/off toggle
is deferred to shipping/settings; off will bypass extraction and cached video
preview display. The subsequent Fan native-action run-through is user-accepted;
see the [execution checks](stacks-plan.md#native-action-execution-checks--2026-09-23).
Dock integration precedes Grid polish.

Cache-bound correction (2026-09-23): failure markers now have an independent
limit so unthumbnailable videos cannot evict previews from other folders.
All 19 Python tests pass, including preview preservation, oldest-marker eviction,
independent byte accounting and the existing expiry/retry/short-budget cases.
