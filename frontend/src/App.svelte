<script>
  // Svelte -> Rust bridge (host injects window.webkit.messageHandlers.dock)
  const toRust = (msg) =>
    window.webkit?.messageHandlers?.dock?.postMessage(JSON.stringify(msg));

  // live tasks (one entry per window), fed by the Rust host
  let tasks = $state([]);
  window.__dock = { setTasks: (t) => (tasks = t) };

  $effect(() => toRust({ type: 'ready' }));

  // collapse windows of the same app into one tile
  let groups = $derived.by(() => {
    const m = new Map();
    for (const t of tasks) {
      const key = t.app_id || t.uuid;
      let g = m.get(key);
      if (!g) {
        g = { key, name: t.name, icon: t.icon, windows: [] };
        m.set(key, g);
      }
      g.windows.push(t);
    }
    return [...m.values()];
  });

  const initial = (g) => ((g.name || '?').trim()[0] || '?').toUpperCase();
  const isActive = (g) => g.windows.some((w) => w.active);
  const allMinimized = (g) => g.windows.every((w) => w.minimized);

  // click: activate the app; if it's already focused, cycle to its next window
  function activate(g) {
    const ws = g.windows;
    const i = ws.findIndex((w) => w.active);
    const target = i === -1 ? ws[0] : ws[(i + 1) % ws.length];
    toRust({ type: 'activate', uuid: target.uuid });
  }

  // right-click: close every window of the app
  function close(g, e) {
    e.preventDefault();
    for (const w of g.windows) toRust({ type: 'close', uuid: w.uuid });
  }
</script>

<div class="dock">
  {#each groups as g (g.key)}
    <button
      class="icon"
      class:active={isActive(g)}
      class:minimized={allMinimized(g)}
      title={g.name}
      onclick={() => activate(g)}
      oncontextmenu={(e) => close(g, e)}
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
  {#if groups.length === 0}
    <span class="empty">no windows</span>
  {/if}
</div>

<style>
  .dock {
    /* hug the icons instead of filling the window */
    width: fit-content;
    max-width: 100vw;
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 8px 14px;
    box-sizing: border-box;
    background: rgba(30, 30, 40, 0.55);
    backdrop-filter: blur(18px);
    border-radius: 18px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    overflow-x: auto;
  }
  .icon {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 52px;
    height: 52px;
    padding: 0;
    border-radius: 14px;
    border: none;
    background: transparent;
    cursor: pointer;
    transition: transform 0.12s ease;
  }
  .icon:hover {
    transform: translateY(-6px) scale(1.06);
  }
  .ico {
    width: 44px;
    height: 44px;
    object-fit: contain;
    -webkit-user-select: none;
    user-select: none;
    pointer-events: none;
  }
  .fallback {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 44px;
    height: 44px;
    border-radius: 12px;
    font-size: 20px;
    font-weight: 600;
    color: white;
    background: rgba(255, 255, 255, 0.14);
  }
  .icon.minimized {
    opacity: 0.5;
  }
  /* running/active indicator dot */
  .icon.active::after {
    content: '';
    position: absolute;
    left: 50%;
    bottom: -5px;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: rgba(120, 170, 255, 0.95);
    transform: translateX(-50%);
  }
  /* window-count badge */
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
