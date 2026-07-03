# svelte-dock — Roadmap / Backlog

Ordered **cheapest effort → meatiest**. Tackle top-down. Keep this file updated
as items land or shift.

## Backlog

1. **Native right-click context menu** _(medium)_
   Current menu is a DOM overlay in the icon layer, so it clips at the plate
   boundary. Re-do as a native menu (QStyle / Kvantum widgets) so it can extend
   beyond the dock surface. Keep the per-app actions (new window, close,
   pin/unpin, minimize/maximize, move to desktop/activity) and the window
   chooser popup (thumbnails/list) for granular per-window raise/restore.

2. **Dock behaviour modes** _(meaty)_
   Dodge-windows, always-on-top, auto-hide, fixed (current). Plus edge-trigger
   to reveal the dock when auto-hidden (a thin always-present hot strip).

3. **Settings UI** _(meaty)_
   In-dock surface to configure the tunables/knobs (sizes, gaps, radius, blur,
   behaviour mode, etc.) and persist them.
   - Includes the **launch-bounce A/C toggle** (already wired as `bounceVariant`
     + `.dock.b-*`, just needs a control).

4. **Pin anything** _(meaty — needs design)_
   Pin arbitrary links / shortcuts, not just app_ids. E.g. a **Trash** item with
   its own dock slot (today Trash groups under Dolphin, which is unwanted).
   Requires a richer pin model than app_id-only.

## Done (recent)

- Drop-to-pin: drag a .desktop from the desktop / a file manager onto the dock
  to pin it. HTML5 drop in the webview (read items via async getAsString — WebKit
  returns '' from getData for external uri-list; parse file:// out of the payload),
  Rust validates each is a real installed app (gio::DesktopAppInfo) and inserts at
  the drop-x index. The row opens a make-way gap (window/plate/input sized off
  renderTiles so no overflow/snap), a redundant drop zoom-flashes the existing
  icon, orange native drop highlight suppressed via *:drop(active) GTK CSS.
- Drag to reorder pinned icons: pointer-drag (native DnD images don't composite
  over the transparent layer-shell surface) with a transform-driven follower,
  animate:flip neighbours, rAF-coalesced moves + deadzone. `reorder` bridge cmd
  rewrites pins.json. Reconcile now follows canonical `tiles` order off-drag so
  running-pinned apps honor pins.json across restarts (was inheriting window
  creation order). Right-click context menu MVP (DOM overlay — clips at plate).
- Full-icon hit target, punchier launch/close anims, frosted native tooltip.
- Animation decoupling from the window-event stream (frontend + Rust coalescing);
  launch bounce finishes its cycle before stopping.
- Input region: transparent icon window no longer eats clicks in its empty areas.
- Scroll over a grouped icon to cycle its windows (delta-capped + cooldown for
  trackpads); click on a fully-minimized group restores all its windows.
- Launch bounce: kept A (double-hop, default), added C (squash & stretch) as a
  switchable variant for the future settings toggle. WebKit inspector enabled.

## Notes / decided

- **Click vs scroll for grouped windows:** left-click = bulk (restore-all /
  minimize which cascades one-by-one via KWin refocus). Scroll = step through
  windows one at a time (each restores the next). One-by-one restore on *click*
  is intentionally not done — it's ambiguous against click-to-minimize; the
  window chooser (item 1) is the real fix.
- **Dev:** WebKit inspector is enabled on the icon webview — right-click a gap
  between icons -> Inspect Element. Console exposes `__bounce('a'|'c')`.
