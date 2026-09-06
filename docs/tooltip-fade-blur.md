# Tooltip fade and blur refresh

The tooltip fades in over 220ms and out over 220ms. A new hover reverses an
unfinished fade from its current opacity. Changes to the label or anchor while
visible do not restart the animation. After the final zero-opacity frame, the
helper parks its mapped surface offscreen, as before.

## Shared opacity

The helper uses `wp_alpha_modifier_v1`, staged before GTK's next surface commit.
It leaves the buffer's text, fill and outline at their normal painted opacity.
Better Blur DX reads the same committed surface multiplier when computing the
tooltip's blur opacity. Content and blur therefore reach zero in the same
compositor state, without coordinating two independent animation timers.

KWin applies this protocol multiplier to its surface item, independently of the
window paint data that Better Blur previously used. See
[KWin's surface alpha handler](https://github.com/KDE/kwin/blob/master/src/scene/surfaceitem_wayland.cpp).
Changing only GTK widget opacity would fade the pixels without providing the
matching blur opacity. A compositor without the alpha protocol retains immediate
show/hide behavior.

The alpha object is created before the first mapped buffer and destroyed before
GTK destroys the Wayland surface. The dock plate does not opt into alpha changes;
it continues to use its existing slide animation.

## Refresh on tooltip changes

Every tooltip update damages the full Wayland surface and invalidates the bubble's
Cairo render node. The old five delayed parent-window redraws are removed.
Resize callbacks also update the blur mask from the actual GTK allocation, and
both the window's minimum and default size follow the requested tooltip size.

The companion Better Blur change invalidates the tooltip's cached region, requests
a cache flush, and repaints the full tooltip area on geometry changes and surface
commits. This covers label changes with identical dimensions and opacity frames,
without depending on the normal background-cache refresh interval. Other windows
retain their existing cache policy.

## Companion effect update

`patches/better-blur-dx-tooltip-opacity.patch` applies to the local Better Blur DX
checkout at revision `56e1b87`:

```sh
git -C /home/rtx/Desktop/kwin-effects-better-blur-dx-2.2.0 apply --check \
  /home/rtx/dev/svelte-dock/patches/better-blur-dx-tooltip-opacity.patch
git -C /home/rtx/Desktop/kwin-effects-better-blur-dx-2.2.0 apply \
  /home/rtx/dev/svelte-dock/patches/better-blur-dx-tooltip-opacity.patch
```

Build and install the updated `better_blur_dx.so` together with the tooltip helper.
Use a backup/rename when replacing an installed effect that KWin still maps. On
this desktop the new effect requires a user-initiated KWin restart, which closes
the session's windows. Installing the library does not update the running effect.

## Validation

The four fade tests cover exact endpoints, repeated label/anchor updates,
interrupted fades, and cancellation before the first frame. All 147 Rust tests
and the release helper builds pass. The effect builds against installed KWin
6.7 headers.

A tooltip-only live Wayland smoke test completed with 46 alpha updates, 50 full
damage requests, intermediate opacity values, full opacity, and a final zero;
the helper exited successfully. This checks the protocol and animation lifecycle.
Live use confirmed the fade-in/out after loading the updated effect. Continue
checking switches between same-width and different-width labels for background
discontinuities, and rapid leave/reentry for stale hiding.
