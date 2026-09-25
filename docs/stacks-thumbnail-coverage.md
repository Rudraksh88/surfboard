# Thumbnail frame coverage — accepted 2026-09-23

Scope correction to the [resume note](stacks-plan.md#resume-note--2026-09-22-tilted-thin-line-beading):
the user accepts the pills. Only thumbnail images and their semi-transparent
outlines are in scope. No pill renderer, label, Fan layout or compositor effect
change is part of this implementation.

`StackItem` draws the photo through `surfaces/thumbnail/ThumbnailSurface.qml`,
outside the supersampled theme-icon layer. The native
module packages `thumbnail.frag` with Qt Shader Tools. The launcher already
watches all files in `stacks/native`, so shader edits trigger its normal build.

The shader evaluates inner and outer rounded rectangles in local coordinates,
then uses screen derivatives to integrate locally straight boundary coverage
over a pixel of the current render target. The two coverage values supply
disjoint weights for the photo and frame, avoiding overlapping alpha at their
shared edge. The initial version drew directly into the window. Curved-edge
coverage uses a local linear approximation, not an exact curve/pixel integral.
The shader quad has transparent padding for antialiasing coverage.

The existing decoded photo is sampled bilinearly with the original aspect-fit
bounds and inset crop. Image decoding, theme icon fallback and the 220ms preview
fade remain in their existing paths. The photo no longer passes through the
outer supersampled/mipmapped layer, so its apparent sharpness can change too.

## Accepted styling and review

The user verified crisp thumbnails, then tuned the appearance and explicitly
requested committing that final look on 2026-09-23. `StackItem` now uses square
corners (radius 0), a 2 logical-pixel white frame at 70% opacity, and a black 50%
drop shadow with blur 1, blurMax 32 and a 4px downward offset. Frame radius now
means the outer radius directly, without adding the frame width. Pills remain
unchanged.

The user's shadow uses `layer.effect: MultiEffect`. Therefore the accepted
version evaluates coverage in that offscreen layer before the Fan rotation,
not at final window resolution. Its bounds clip some exterior antialiasing
coverage: the 62×40 square-frame GPU fixture at DPR 1.5 measured resting
brightness area 595.40 versus ideal 617.40 (about 3.6% lower). Rotation/scale
checks compare this path to its actual resting raster; they do not claim exact
analytic coverage or absence of local beading. The user's visual acceptance is
the evidence for the desired final appearance.

The soft shadow also enters the same surface alpha used by compositor blur.
There is no separate blur-mask exclusion. The user's explicit acceptance of
this shadow and instruction to commit supersede the earlier no-in-surface-shadow
direction for this thumbnail treatment; they do not establish shadow exclusion.
No compositor settings or pill paths were changed. Future changes should retain
this distinction rather than describing the accepted result as a shadow-free,
final-resolution rendering path.

Update 2026-09-26: the accepted look depends on the stack publishing its
`alpha-threshold` blur shape (`BlurShape`), so blur under the shadow fades with
the shadow's alpha. Without it, silhouette mode blurs the shadow's backdrop out
to a hard contour. See
[the publisher entry](stacks-plan.md#thumbnail-shadows-blur-shape-publisher-restored--2026-09-26).

## Validation

- Native Release configure/build passed, including shader compilation.
- Native CTest 4/4 passed across the initial run and the fileactions rerun.
  The sandbox initially blocked the KIO runtime socket; fileactions passed with
  access to that socket. QML interaction check passed.
- Wayland GPU tests: 7 passes including setup/cleanup. The white frame's
  integrated brightness over black stayed within 2.5% of its analytic alpha
  area at 0, 7 and 17 degrees, fractional positions, and scale 0.8. A tilted
  opaque photo retained its center RGB, with black exterior pixels.
- Live Fan and Grid runs on Downloads (read-only): selected 8 and 50 of 9,001
  entries, rendered captures, and exited through the terminal frame without
  shader errors. Captures: `build/thumbnail-coverage-fan.png` and
  `build/thumbnail-coverage-grid.png`. The Fan capture contains frame pixels at
  alpha 76/255, with partial-alpha edge pixels.
- A temporary copy of the old `StackItem` produced
  `build/thumbnail-coverage-before.png` for thumbnail comparison. That direct
  invocation used default tooltip settings; do not use its pills as a baseline.

The above captures and seven-test result describe the initial 2026-09-22 version.
Review on 2026-09-23: native build, CTest 4/4, interaction check, and GPU tests
9/9 (including setup/cleanup) pass. The expanded GPU check covers the accepted
square/70% frame and shadow layer, with integrated brightness within 2.5% of
its resting raster after rotation/scale, and unchanged photo center RGB.
The final Fan run selected 8 of 9,032 entries in 31.73ms and completed its
capture/terminal frame. Final captures use `build/thumbnail-accepted-fan.png`
and `build/thumbnail-accepted-grid.png`.

Captures exclude compositor blur. The user has accepted the live appearance;
independent shadow/blur exclusion remains unverified. Integrated brightness
tests do not measure local edge continuity. Subsequent timing evidence is below.

Reproduce the GPU checks after building the native module:

```sh
QML_IMPORT_PATH="$PWD/build/stacks-native" /usr/lib/qt6/bin/qmltestrunner \
  -input stacks/ui/tests/tst_ThumbnailSurface.qml
bash scripts/stacks-run.sh --folder ~/Downloads --view fan
```

Use a GPU-backed Qt Quick renderer for the coverage tests; the software backend
does not execute ShaderEffect.

## Performance check — 2026-09-23

Twelve short warm Wayland runs on Radeon 880M / Mesa 26.1.3, reported DPR 2 and
120 Hz compared the accepted shadow, zero-alpha shadow with its layer still
enabled, and a layer bypass. Frozen Downloads selection: Fan 8 previews;
Grid 50 items with 48 previews. Two runs per variant/view, reversed variant
order on the second pass; repeated Fan motion and Grid scrolling.

Median application GPU times (shadow / zero-alpha / bypass): Fan
0.0636 / 0.0618 / 0.0529 ms; Grid 0.2524 / 0.2465 / 0.1992 ms. All variants
maintained roughly 120 animation updates/sec; none of the 5,208 measured update
intervals exceeded 12.5ms. Each 1.6s idle interval had two settling render frames,
with no continuous redraw. Instrumented Grid CPU usage averaged approximately
18% of one core with shadows versus 13% with the layer bypassed; CPU results
were noisier and include verbose logging overhead.

GPU timestamps exclude KWin/compositor blur; animation intervals are not Wayland
presentation feedback. This is a short warm comparison, not a cold-start or
sustained-load result. Raw logs, harness and full report are local artifacts in
`build/thumbnail-perf-2026-09-23/`; production code was unchanged by the benchmark.

User decision: retain Fan shadows. Settings will eventually expose frame width,
color/opacity, radius and a shadow toggle that bypasses the effect/layer when
off. Grid's shadow treatment will be decided during Grid polish, after Fan is
finished; its existing background may make thumbnail shadows unnecessary.
