# Pointed context-menu blur

`menu-arrows.patch` is the compositor companion to the dock's **Show menu
arrows** setting. It targets the local Better Blur DX fork at commit
`c3f95d4` (`fix(tooltip): synchronize blur opacity and refresh cached
backgrounds`), which already includes the dock's tooltip and thumbnail masks.
It is not a patch for an unmodified upstream release.

The patch recognises the helper's body-and-arrow blur metadata per root
surface, applies the existing antialiased pointed mask with the menu radius,
and confines curved-arrow distance calculations to the arrow's vicinity.
Native root menus and submenus retain their existing mask. No new blur pass,
effect reload, or shader compilation is needed when toggling menu arrows.
The dock setting defaults off and applies on the next menu opening.

From this dock checkout, apply and build against the local compositor source:

```sh
git -C /home/rtx/Desktop/kwin-effects-better-blur-dx-2.2.0 apply --check "$PWD/integrations/better-blur-dx/menu-arrows.patch"
git -C /home/rtx/Desktop/kwin-effects-better-blur-dx-2.2.0 apply "$PWD/integrations/better-blur-dx/menu-arrows.patch"
cmake -S /home/rtx/Desktop/kwin-effects-better-blur-dx-2.2.0 -B build/better-blur-dx -DCMAKE_BUILD_TYPE=Release
cmake --build build/better-blur-dx --target better_blur_dx --parallel 2
```

Install the resulting `build/better-blur-dx/src/better_blur_dx.so` to the
existing effect's plugin location, then reload Better Blur DX or log out and
back in once. Build and install the dock normally; there is no Cargo feature
or CMake arrow flag. Both components must be updated for smooth pointed blur.

The integer Wayland blur region carries geometry metadata, not antialiasing
coverage. Stock KWin and older builds of this fork cannot reconstruct the
pointed silhouette from it. Leave arrows off when using those compositors.

Validation on Qt 6.11.1 / KWin 6.7.0 includes native helper rendering checks,
runtime setting and preset round trips, and a GPU comparison of 192 mask
cases across fractional scales, arrow heights, offsets, and feather widths.
The optimized mask matched every reference pixel. On an AMD Radeon 880M,
the isolated 510×594 mask draw fell from about 55µs to 14.5µs; these are not
measurements of total menu latency.

A nested KWin session loaded the built plugin and exercised native → pointed
→ moved arrow → native in one resident helper at 150% scale. Compositor
screenshots confirmed smooth body and arrow edges; the native screenshots
before and after were pixel identical. The layer surface's identity comes
from the executable name, so integration probes must also run as
`surfboard-menu`, not just set Qt's application name or desktop file name.
