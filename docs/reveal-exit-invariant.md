# Reveal exit and magnification handoff

## Scope

This note records the intermittent exit race that affected edge-triggered reveals in
`auto_hide` and obstructed `dodge_windows` modes. It was fixed on 2026-08-17.

The reproduction was:

1. Trigger a reveal from the screen edge.
2. Let the reveal and magnification reach full zoom.
3. Move the pointer away immediately.
4. Repeat quickly.

Roughly one run in five left the icons at maximum zoom with the pointer already gone.
Early fixes changed that into a resting-width pause before the dock finally slid down.
Both symptoms had the same underlying problem: visibility teardown was waiting on the
cross-surface handoff instead of obeying pointer absence directly.

## Relevant state

An edge reveal crosses two native input surfaces:

- the bottom trigger strip, which owns the pointer while the dock is hidden and while
  icon input is locked during the reveal;
- the icon window, whose input region is enabled after the reveal finishes.

The frontend is seeded from trigger-strip coordinates so magnification can animate
during the reveal. That seed makes the frontend believe the pointer is inside before
the icon window has received a real enter. A bounded handoff lease protects the normal
strip-to-icon crossing: the trigger strip must not release the pointer before the icon
input region has committed.

Three host flags describe the ownership boundary:

- `pointer_inside`: the icon surface owns the pointer;
- `edge_inside`: the trigger strip owns the pointer;
- `hover_outside`: the frontend has already been told that hover ended.

A reveal hover seed is abandoned when both native surfaces are empty while
`hover_outside` is still false.

## What the trace proved

`SURFBOARD_HOVER_DEBUG=1` captured the failing sequence across GTK and the frontend.
The frontend continued at 30–31 frames per 250 ms, so this was not another WebKit rAF
stall. On failed cycles its final state was consistently:

```text
amount=1.000 target=1 inside=true
GTK: pointer_inside=false, edge_inside=false
```

No icon-surface leave arrived. The only eventual teardown was `set_hidden(true)`, which
explained why the problem appeared to recover by itself.

The original 250 ms stale-seed fallback did not run in hiding modes. Moving cleanup to
the handoff's 150 ms expiry was also insufficient: with a configured zero hide delay,
the reveal path used a 100 ms edge grace. Hide could therefore cancel the handoff timer
before it cleared the hover seed.

An independent 50 ms hover check removed the peak-zoom hold, but exposed the second
ordering bug. It began zoom-out while the visibility handoff still made
`wants_hidden()` false. When the lease eventually expired, `reconcile()` started a new
100 ms edge grace. The icons reached rest before the slide began, producing a visible
rest-pose pause.

## Final invariant

Once reveal input is committed, native pointer ownership decides visibility:

> If neither the trigger strip nor the icon surface owns the pointer, release the
> handoff and let the dock hide. Magnification state never gates that decision.

The implementation applies that invariant as follows:

1. After reveal completion, allow one 16 ms frame for a genuine strip-to-icon crossing
   to arrive.
2. Require the current reveal generation, a visible/idle reveal state, both native
   pointer flags to be false, and the frontend hover flag to still be inside.
3. Send `pointerLeft` to clean up presentation state.
4. Cancel and expire any pending edge handoff immediately. This removes the
   `wants_hidden()` blocker and reconciles visibility in the same path.
5. Apply the 100 ms minimum edge grace only while the reveal is still travelling.
   After `RevealPhase::Idle`, the user's configured hide delay is used unchanged;
   therefore a zero-delay hide starts immediately.

The same one-frame check is armed when an idle trigger strip reports leave, covering a
pointer that lingered until after the normal handoff lease had already ended.

This does not make a normal reveal retract while the pointer is moving onto the dock:
an icon enter within the frame sets `pointer_inside`, invalidating the empty-surface
condition. It also remains generation-gated, so a callback from an older reveal cannot
hide a newer one. `wants_hidden()` continues to enforce mode policy, settings/menu/
thumbnail holds, drag state, obstruction state, and startup choreography.

## Temporary capture after edge contact

With sensitivity set to 1px, moving up by a single pixel used to release the strip
while icon input was still locked. Pointer contact with the configured edge now
expands the input band to at least 24px, including during the brief cooldown after a
hide so rapid retries get the same tolerance. It stays expanded
through dwell and the reveal animation, then returns to the configured sensitivity
250ms after reveal completion. Entering the icons, leaving the wider strip, hiding,
or applying settings clears the expansion early. Sensitivities of 24px or more retain
their configured height; drag-and-drop does not arm this pointer capture.

The invisible backing surface is allocated at `max(configured sensitivity, 24px)`.
Only its bottom-aligned input region expands; the remaining area passes input through
while inactive. Resizing the window at edge contact would itself risk a synthetic
leave and shift the coordinates used to seed magnification. Keeping its geometry
stable avoids both. The settings hint still paints the configured strip height.

This expansion never becomes a visibility lease. A pointer that leaves the wider
band follows the existing exit and hide policy. Icon input still commits before the
strip cuts its hole. The capture deadline cannot be extended by mouse motion or a
late completion callback. An initial timeout of reveal delay plus animation duration
plus 2000ms bounds capture if the frontend stalls before reporting completion.

The additional `reveal_state_tests` cover 1px activation versus movement within the
expanded band, click-through over the icon handoff hole, larger configured heights,
and expiry after both normal completion and a stalled reveal. Live acceptance should
repeat rapid edge approaches with 1px sensitivity in both hiding modes, including a
small upward movement during dwell/reveal, a full departure, and a stationary pointer
beside the dock until the band contracts.

## Foreground window coverage

The trigger stays on the Overlay layer. Moving it to Top lets the sliding plate's
input region take the pointer while icon input is still locked, interrupting the
reveal. Fullscreen and Keep Above coverage is instead subtracted from the trigger's
input region using compositor window snapshots. Only covered portions are removed;
normal maximization remains eligible for edge reveal.

The coverage cache respects minimization, desktops, Show Desktop, and fullscreen
stacking. An inactive fullscreen window yields to another active window on its
output, while an active transient keeps its fullscreen parent raised. Coordinates
are global logical pixels, including on offset and fractionally scaled outputs.
If coverage appears during a reveal or hover, the host releases pointer ownership
and explicitly clears the synthetic hover seed. No polling timer is involved.

## Regression checks

The pure ownership predicate is covered by `reveal_state_tests`: abandonment is true
only when the icon and trigger surfaces are both empty and the frontend still holds a
hover seed.

The final change passed the complete Rust suite (90 tests across the host and helper
binaries). It was then verified manually with repeated rapid edge reveal, full-zoom,
and leave cycles using `dodge_windows`, zero reveal/hide delay, and a 300 ms visibility
animation—the timing that reproduced the race most reliably.
