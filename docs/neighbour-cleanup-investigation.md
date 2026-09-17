# Resting-neighbour cleanup investigation — 2026-09-17

The deferred question was whether resting-size neighbours need pixel alignment
or WebKit layer rebuilding while another icon stays magnified. These are separate
operations; this investigation applies them independently in a temporary view.
The production frontend remains unchanged from the verified `549556d` state.

## Reproduction

Build `frontend/dist`, then run from the repository root in a graphical session:

```sh
python3 scripts/probe-neighbour-cleanup.py --offset 17
python3 scripts/probe-neighbour-cleanup.py --offset 330
```

Requires Python GI, GTK4, WebKit 6.0, and Pillow. Each run opens a temporary
1100×320 window using the built frontend, serves it on an ephemeral loopback
port, and seeds eleven synthetic fine-detail icons. It does not communicate
with or change the running dock. Physical pointer events are blocked inside the
test page so they cannot override the synthetic cursor. An initial exploratory
run without that isolation produced different poses and was excluded from the
fresh-versus-swept comparison.

The sequence captures cold rest, a fresh held zoom, a sweep across all icons,
the same held zoom again, and a repeated stationary capture. It then aligns only
exactly resting-size neighbours to the page device-pixel grid, restores their
original offsets, and separately rebuilds their layers using a batched display
toggle and repaint from copies of the same canvas pixels.

Images, geometry, and `summary.json` go into
`/tmp/surfboard-cleanup-probe/<offset>/` by default. `--output` overrides the root.
These are **WebKit page-buffer snapshots**, not screenshots of the final GTK/KWin
output. On the tested display, the GTK surface scale was 1.5 and page DPR was 2.

## Observations

| Comparison | Center +17px | Center +330px |
| --- | --- | --- |
| Resting-neighbour horizontal misalignment | ~0.10 device px | ~0.12 device px |
| Fresh hold versus same hold after sweep | Pixel-identical | Pixel-identical |
| Stationary hold versus repeat 400ms later | Pixel-identical | Pixel-identical |
| Alignment-only change, max RGB channel difference | 17 / 255 | 21 / 255 |
| Restoring original offsets versus original hold | Pixel-identical | Pixel-identical |
| Layer reset/repaint versus restored baseline | Pixel-identical | Pixel-identical |

Alignment moved the exact-rest neighbours by about 0.05–0.06 CSS pixels in these
poses. In the center +17px fixture, comparing the 100×100-device-pixel icon crops
of the two outermost neighbours against their cold-rest crops gave mean absolute
RGB differences of ~1.37 channel levels before alignment and zero afterward.
Interior crops can also contain shadows from neighbouring enlarged icons, so
they are not an isolated icon reference.

## Decision and limits

There is a measurable alignment difference while the row is held magnified.
There was **no reproduced stationary temporal shimmer** and **no captured benefit
from per-neighbour layer rebuilding**, including after those icons had zoomed.
This does not disprove effects in the final fractional-scale compositor output,
other icon artwork, or other configurations. It is not a frame-time benchmark.

Keep the verified rendering behavior. Do not add layer resets or forced layout
during magnification based on these results. If a visible neighbour defect is
reported again, the next narrowly scoped experiment is alignment only after
motion settles, with a before/after comparison of final compositor screenshots.
That experiment must also check for a visible correction when stopping and
resuming motion; an off-grid coordinate alone does not justify automatic snapping.
