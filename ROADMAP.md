# svelte-dock — Roadmap / Backlog

Ordered **cheapest effort → meatiest**. Tackle top-down. Keep this file updated
as items land or shift.

## Backlog

1. **Launch bounce revamp** _(cheap)_
   The current bounce is a good experiment, not final. Try a revamped version
   and keep whichever reads better — may revert to the current one.

2. **Scroll to cycle grouped windows** _(cheap)_
   Wheel over a grouped icon cycles through that app's windows (activate the
   next/prev window uuid). Reuse the existing `activate` bridge command.

3. **Right-click context menu on apps** _(medium)_
   Match the default Plasma taskmanager plasmoid's per-app menu: new window,
   close, pin/unpin, minimize/maximize, move to desktop/activity, etc.

4. **Drag to reorder icons** _(medium)_
   Drag icons to organize; persist positions across restarts (extend the pins
   store with an explicit order).

5. **Dock behaviour modes** _(meaty)_
   Dodge-windows, always-on-top, auto-hide, fixed (current). Plus edge-trigger
   to reveal the dock when auto-hidden (a thin always-present hot strip).

6. **Settings UI** _(meaty)_
   In-dock surface to configure the tunables/knobs (sizes, gaps, radius, blur,
   behaviour mode, etc.) and persist them.

7. **Pin anything** _(meaty — needs design)_
   Pin arbitrary links / shortcuts, not just app_ids. E.g. a **Trash** item with
   its own dock slot (today Trash groups under Dolphin, which is unwanted).
   Requires a richer pin model than app_id-only.

## Done (recent)

- Full-icon hit target, punchier launch/close anims, frosted native tooltip.
- Animation decoupling from the window-event stream (frontend + Rust coalescing);
  launch bounce finishes its cycle before stopping.
- Input region: transparent icon window no longer eats clicks in its empty areas.
