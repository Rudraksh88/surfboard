# The GTK 4.24 / KWin 6.8 system upgrade (2026-11-04)

On 2026-11-04 a full system upgrade (1,177 packages) moved the desktop to:

- KWin 6.8.2 (from 6.7.0) and layer-shell-qt 6.8.2;
- GTK 4.24.1 (from 4.22.4), GLib 2.90 and Wayland 1.26;
- Qt 6.12.0 (from 6.11.1) and Quickshell 0.3.2 (from 0.3.0);
- Mesa 26.2 and new Breeze, Papirus and Adwaita icon themes.

Five things broke or had to be rebuilt. Release 104 restored the dock
pixel for pixel; the user verified it live on 2026-11-04.

## What broke

| Area | Symptom | Fix |
|---|---|---|
| Better Blur DX | Not loaded: no `/org/kde/KWin/Effects/BetterBlurDX` D-Bus object, so no shape for the plate | Rebuild the fork against KWin 6.8 (outside this repository) |
| Stacks native module | Uses private Qt APIs. The installed release 102 was built against Qt 6.11; new Quickshell processes (dock surface restarts, Settings, folder stacks) would refuse to start (`qt-versions.json`) | Release 103, the first package built against Qt 6.12 |
| QML test runner | Five preset checks compared `JSON.stringify` output, which depends on key order and broke under Qt 6.12 | Release 103: compare message contents structurally |
| Plate and tooltip | Both GTK helpers died at start: `Error 71 (Protocol error)`, then `VK_ERROR_SURFACE_LOST_KHR`. No plate, no tooltips | Release 104, below |
| One rig tile | Rendered as a placeholder icon | None: icon theme data |

## The plate and tooltip: GTK now owns the background effect

### Diagnosis

The helpers were run under `WAYLAND_DEBUG=1` in a private headless KWin
(`kwin_wayland --virtual` with its own D-Bus session), so nothing touched
the user's session. KWin's last message named the cause:

```
wl_display#1.error(nil, 0, "surface already has an associated blur object")
```

Earlier in the trace, GDK binds `ext_background_effect_manager_v1` and calls
`get_background_effect` for its own `wl_surface` when it maps. GTK 4.24
(from the 4.23 series) does this for every surface, whenever the
compositor offers the global, to support CSS `backdrop-filter`
(`gdk/wayland/gdksurface-wayland.c`). There is no `GDK_DISABLE` key or public
API for it. `src/bin/surfboard_plate/wayland_mask.rs` then requested a
second effect object for the same surface, as it always had. KWin 6.8
rejects a second one, and a protocol error ends the client's whole
connection.

Two more facts constrained the fix:

- KWin 6.8 no longer offers `org_kde_kwin_blur`, so there is no other
  protocol to send a blur region on. KWin advertises the blur capability on
  `ext_background_effect` only while a blur effect (Better Blur DX) is loaded.
- Simply not creating our object stops the crash but loses the plate's
  frost. Better Blur's alpha-threshold mode, which the plate uses, blurs only
  inside the bounding box of the client's blur region, and the plate would
  have none. The tooltip's pointed-mask mode ignores the region, so the
  tooltip looked fine either way. Only the full-resolution comparison caught
  this; a downscaled view did not.

### The fix (release 104)

GDK sets the region of its own effect object from the surface's content:
`gsk_render_node_compute_background_blur` in `gsk/gskblurutils.c` walks the
frame's render nodes. A blur node of at least radius 20 over a pasted copy
of the background marks its area as background blur. Fill, clip and
rounded-clip nodes clip that area; fill paths are rasterised to a 1-bit
bitmap at pixel centres. GDK sends the result on the commit of the frame
that drew it.

So, under GTK 4.23 and later, `wayland_mask` creates no effect object of
its own. Each helper window's only child is a `BlurRegion` widget wrapping
its content (the plate canvas; the tooltip overlay). `SurfaceEffect::apply`
hands it the same span rectangles the protocol path sends. Its snapshot,
drawn before the content, is:

1. `gtk_snapshot_push_copy`: the background so far, which is the window's
   transparent background;
2. `gtk_snapshot_push_fill` with a path made of the span rectangles;
3. `gtk_snapshot_push_blur` at radius 20, GTK's background-blur threshold;
4. `gtk_snapshot_append_paste` of that copy over the spans' bounds.

Integer span rectangles rasterised at pixel centres come back as exactly
the same pixels. The blur of fully transparent pixels stays fully
transparent, so the client's own pixels do not change. The gtk4-rs 0.9
bindings predate these GTK 4.14 and 4.22 calls, so they are resolved with
`dlsym` at run time; the binary still loads on older GTK. With GTK older
than 4.23, nothing changes: the helpers create their own effect object (or
use the legacy KDE protocol) and set the region directly.

Rejected alternatives:

- **Wrapping the region nodes in opacity 0, to skip rendering.**
  `GtkSnapshot` replaces an opacity-0 subtree with a transparent colour
  node, so the region disappears.
- **Reaching GDK's private effect object.** No API exposes it.
- **CSS `backdrop-filter` on a widget.** The region would follow the
  widget's box or its circular border radius, not the squircle spans.

`SURFBOARD_BLUR_REGION_DEBUG=1` logs every new span list (`[blur-region]`),
for comparison against `WAYLAND_DEBUG`'s `wl_region.add` calls.

### Evidence (Wayland rig, 2026-11-04)

- **The region is exact.** Each helper ran under `WAYLAND_DEBUG` with its
  own stderr file. Every region GDK sent matched one logged span list pixel
  for pixel, with none extra: 146 of 146 for the plate and 35 of 35 for the
  tooltip. There were no protocol errors.
- **The picture is identical to the old code path.** On the upgraded
  system, the helpers were run against GTK 4.22.4 from the Arch archive
  (`LD_LIBRARY_PATH`), which takes the direct protocol path. These shots
  are bit-identical, between the checkout and that leg and between package
  104 and that leg:
  - `restart-rest`, `stare-mid-3-4`, `stare-t10` and `stare-t22`;
  - `dodge-revealed` and `dodge-hidden`.

  Where a rerun differed, it was by one level on a few hundred icon-row
  pixels, and two runs of the same build differ the same way.
- **The cost is negligible.** The plate was driven standalone, about 55
  paints a second for 5.6 s, with three runs per leg alternated. GPU engine
  time (DRM fdinfo) was 34.9 ms against 33.8 ms, about 4 µs a frame. CPU was
  44.7 against 43.7 ticks, within noise.
- **Live (user, 2026-11-04):** after installing release 104, everything is
  as before the upgrade, pixel for pixel.

The 1 November rig shots are not a parity reference. Both code paths differ
from them the same way, by at most 10 levels on the plate outline's corner
arcs. Those shots were rendered with the rig's 26 September copy of Better
Blur DX, which predates the 21 October edge fixes
([squircle-surfaces.md](squircle-surfaces.md)).

## Rig lessons

- `~/dev/surfboard-grid-rig/nested/qtplugins` holds a copy of Better Blur DX
  that shadows the system plugin. After the upgrade the old copy (KWin 6.7
  ABI) failed to load, which looked like a dock bug. Re-copy the system
  plugin whenever the fork is rebuilt.
- A host started from an extracted package (`RIG_DOCK=<extract>/usr/bin/surfboard`)
  runs the **installed** helpers from `/usr/lib/surfboard`: `paths::helper`
  takes siblings first, then the compiled-in libexec path. To test a
  package's own plate and tooltip, symlink them next to the extracted
  binary, and check the `[plate] built=` line.
- For a same-system A/B against older GTK, wrapper scripts in a scratch
  tree can point only the helpers at an archived GTK build. The same wrappers
  can give each helper its own `WAYLAND_DEBUG` file.

## Watch for

- The version gate is `gtk_owns_background_effect()`: GTK 4.23 or later.
- If a later GTK changes how it computes the region (its blur threshold, or
  fill rasterisation), the region could drift. Re-check with
  `SURFBOARD_BLUR_REGION_DEBUG=1` and `WAYLAND_DEBUG=1`.
- GDK applies the region only through its own effect object, which exists
  only when KWin offers `ext_background_effect_manager_v1`.
- The Qt helpers (menu, thumbnailer, dialog) and the QML surfaces did not
  need changes for this upgrade.
