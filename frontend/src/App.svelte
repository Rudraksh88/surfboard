<script>
  // Svelte -> Rust bridge (host injects window.webkit.messageHandlers.dock)
  const toRust = (msg) =>
    window.webkit?.messageHandlers?.dock?.postMessage(JSON.stringify(msg));

  // live state, fed by the Rust host
  let tasks = $state([]); // one entry per window
  let pins = $state([]); // [{ app_id, name, icon }]
  window.__dock = {
    setTasks: (t) => (tasks = t),
    setPins: (p) => (pins = p),
  };

  $effect(() => toRust({ type: 'ready' }));

  // report the pill's size so the host window hugs it (no full-width strip)
  let dockEl = $state(null);
  $effect(() => {
    if (!dockEl) return;
    const report = () => {
      const r = dockEl.getBoundingClientRect();
      toRust({ type: 'resize', w: Math.ceil(r.width) + 2, h: Math.ceil(r.height) + 2 });
    };
    const ro = new ResizeObserver(report);
    ro.observe(dockEl);
    report();
    return () => ro.disconnect();
  });

  // Merge pinned apps with running windows into the displayed tile list.
  let tiles = $derived.by(() => {
    const running = new Map(); // app_id -> { app_id, name, icon, windows }
    for (const t of tasks) {
      const key = t.app_id || t.uuid;
      let g = running.get(key);
      if (!g) {
        g = { app_id: t.app_id, name: t.name, icon: t.icon, windows: [] };
        running.set(key, g);
      }
      g.windows.push(t);
    }

    const out = [];
    const used = new Set();
    for (const p of pins) {
      const g = running.get(p.app_id);
      if (g) {
        out.push({ ...g, pinned: true });
        used.add(p.app_id);
      } else {
        out.push({ app_id: p.app_id, name: p.name, icon: p.icon, windows: [], pinned: true });
      }
    }
    for (const [key, g] of running) {
      if (used.has(key)) continue;
      out.push({ ...g, pinned: false });
    }
    return out;
  });

  const keyOf = (g) => g.app_id || g.windows[0]?.uuid;
  const initial = (g) => ((g.name || '?').trim()[0] || '?').toUpperCase();
  const isRunning = (g) => g.windows.length > 0;
  const isActive = (g) => g.windows.some((w) => w.active);
  const allMinimized = (g) => isRunning(g) && g.windows.every((w) => w.minimized);

  // --- parabolic magnification (macOS-style) ---
  const BASE = 44; // resting icon size (px)
  const BUMP = 0.9; // max extra scale directly under the cursor
  const RADIUS = 140; // px falloff radius
  let btns = []; // per-tile element refs
  let scales = $state([]);

  const size = (i) => Math.round(BASE * (scales[i] ?? 1));

  function magnify(e) {
    const x = e.clientX;
    scales = btns.map((b) => {
      if (!b) return 1;
      const r = b.getBoundingClientRect();
      const center = r.left + r.width / 2;
      const d = Math.abs(x - center) / RADIUS;
      const f = d < 1 ? 1 - d * d : 0; // parabola, 0 outside radius
      return 1 + BUMP * f;
    });
  }
  const resetZoom = () => (scales = []);

  // left-click: activate the app (cycle its windows) or launch it if not running
  function primary(g) {
    if (!isRunning(g)) {
      if (g.app_id) toRust({ type: 'launch', app_id: g.app_id });
      return;
    }
    const ws = g.windows;
    const i = ws.findIndex((w) => w.active);
    const target = i === -1 ? ws[0] : ws[(i + 1) % ws.length];
    toRust({ type: 'activate', uuid: target.uuid });
  }

  function togglePin(g, e) {
    e.preventDefault();
    if (!g.app_id) return;
    toRust({ type: g.pinned ? 'unpin' : 'pin', app_id: g.app_id });
  }

  function auxclick(g, e) {
    if (e.button !== 1) return;
    e.preventDefault();
    for (const w of g.windows) toRust({ type: 'close', uuid: w.uuid });
  }
</script>

<div class="dock" bind:this={dockEl} onmousemove={magnify} onmouseleave={resetZoom}>
  {#each tiles as g, i (keyOf(g))}
    <button
      class="icon"
      class:active={isActive(g)}
      class:running={isRunning(g)}
      class:minimized={allMinimized(g)}
      class:idle={!isRunning(g)}
      title={g.name}
      style="width:{size(i)}px;height:{size(i)}px"
      bind:this={btns[i]}
      onclick={() => primary(g)}
      oncontextmenu={(e) => togglePin(g, e)}
      onauxclick={(e) => auxclick(g, e)}
    >
      {#if g.icon}
        <img class="ico" src={g.icon} alt={g.name} draggable="false" />
      {:else}
        <span class="fallback">{initial(g)}</span>
      {/if}
      {#if g.windows.length > 1}
        <span class="count">{g.windows.length}</span>
      {/if}
    </button>
  {/each}
  {#if tiles.length === 0}
    <span class="empty">no windows</span>
  {/if}
</div>

<style>
  .dock {
    width: fit-content;
    display: flex;
    gap: 6px;
    align-items: flex-end; /* icons grow upward from a common baseline */
    padding: 8px 12px;
    box-sizing: border-box;
    background: rgba(30, 30, 40, 0.55);
    backdrop-filter: blur(18px);
    border-radius: 18px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    overflow: visible;
    /* the pill widens as icons grow; ease it for a smooth expand/contract */
    transition: padding 160ms ease-out;
  }
  .icon {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    border-radius: 12px;
    border: none;
    background: transparent;
    cursor: pointer;
    /* eased size = smooth zoom while following the cursor and smooth settle */
    transition: width 160ms ease-out, height 160ms ease-out;
    will-change: width, height;
  }
  .ico {
    width: 100%;
    height: 100%;
    object-fit: contain;
    -webkit-user-select: none;
    user-select: none;
    pointer-events: none;
  }
  .fallback {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    border-radius: 12px;
    font-size: 20px;
    font-weight: 600;
    color: white;
    background: rgba(255, 255, 255, 0.14);
  }
  .icon.idle {
    opacity: 0.55;
  }
  .icon.minimized {
    opacity: 0.5;
  }
  .icon.running::after {
    content: '';
    position: absolute;
    left: 50%;
    bottom: -5px;
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.45);
    transform: translateX(-50%);
  }
  .icon.active::after {
    width: 6px;
    height: 6px;
    background: rgba(120, 170, 255, 0.95);
  }
  .count {
    position: absolute;
    top: -3px;
    right: -3px;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    box-sizing: border-box;
    border-radius: 8px;
    background: rgba(120, 170, 255, 0.95);
    color: #0b1020;
    font-size: 11px;
    font-weight: 700;
    line-height: 16px;
    text-align: center;
  }
  .empty {
    color: rgba(255, 255, 255, 0.4);
    font-size: 13px;
    padding: 0 8px;
  }
</style>
