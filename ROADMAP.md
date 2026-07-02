# svelte-dock — Roadmap / Backlog

Ordered **cheapest effort → meatiest**. Tackle top-down. Keep this file updated
as items land or shift.

## Backlog

1. **Launch bounce revamp** _(cheap)_
   The current bounce is a good experiment, not final. Try a revamped version
   and keep whichever reads better — may revert to the current one.

2. **Right-click context menu on apps** _(medium)_
   Match the default Plasma taskmanager plasmoid's per-app menu: new window,
   close, pin/unpin, minimize/maximize, move to desktop/activity, etc.
   - Also the home for a **window chooser** popup (thumbnails/list of the
     group's windows). That's the "proper" answer to granular per-window
     restore/raise on click — avoids the ambiguity of overloading left-click
     (see below). Left-click stays bulk (restore-all / minimize-cascade),
     scroll steps windows one-by-one.

3. **Drag to reorder icons** _(medium)_
   Drag icons to organize; persist positions across restarts (extend the pins
   store with an explicit order).

4. **Dock behaviour modes** _(meaty)_
   Dodge-windows, always-on-top, auto-hide, fixed (current). Plus edge-trigger
   to reveal the dock when auto-hidden (a thin always-present hot strip).

5. **Settings UI** _(meaty)_
   In-dock surface to configure the tunables/knobs (sizes, gaps, radius, blur,
   behaviour mode, etc.) and persist them.

6. **Pin anything** _(meaty — needs design)_
   Pin arbitrary links / shortcuts, not just app_ids. E.g. a **Trash** item with
   its own dock slot (today Trash groups under Dolphin, which is unwanted).
   Requires a richer pin model than app_id-only.

## Done (recent)

- Full-icon hit target, punchier launch/close anims, frosted native tooltip.
- Animation decoupling from the window-event stream (frontend + Rust coalescing);
  launch bounce finishes its cycle before stopping.
- Input region: transparent icon window no longer eats clicks in its empty areas.
- Scroll over a grouped icon to cycle its windows (delta-capped + cooldown for
  trackpads); click on a fully-minimized group restores all its windows.

## Notes / decided

- **Click vs scroll for grouped windows:** left-click = bulk (restore-all /
  minimize which cascades one-by-one via KWin refocus). Scroll = step through
  windows one at a time (each restores the next). One-by-one restore on *click*
  is intentionally not done — it's ambiguous against click-to-minimize; the
  window chooser (item 2) is the real fix.
