<script>
  // Svelte -> Rust bridge (host injects window.webkit.messageHandlers.dock)
  const toRust = (msg) =>
    window.webkit?.messageHandlers?.dock?.postMessage(JSON.stringify(msg));

  // live tasks, fed by the Rust host via window.__dock.setTasks(...)
  let tasks = $state([]);
  window.__dock = { setTasks: (t) => (tasks = t) };

  // ask the host for the current list once we're mounted
  $effect(() => toRust({ type: 'ready' }));

  const label = (t) => t.title || t.app_id || 'window';
  const initial = (t) =>
    ((t.app_id || t.title || '?').trim()[0] || '?').toUpperCase();

  const activate = (t) => toRust({ type: 'activate', uuid: t.uuid });
  const close = (t, e) => {
    e.preventDefault();
    toRust({ type: 'close', uuid: t.uuid });
  };
</script>

<div class="dock">
  {#each tasks as t (t.uuid)}
    <button
      class="icon"
      class:active={t.active}
      class:minimized={t.minimized}
      title={label(t)}
      onclick={() => activate(t)}
      oncontextmenu={(e) => close(t, e)}
    >
      {initial(t)}
    </button>
  {/each}
  {#if tasks.length === 0}
    <span class="empty">no windows</span>
  {/if}
</div>

<style>
  .dock {
    height: 100%;
    display: flex;
    gap: 10px;
    align-items: center;
    justify-content: center;
    padding: 8px 14px;
    box-sizing: border-box;
    background: rgba(30, 30, 40, 0.55);
    backdrop-filter: blur(18px);
    border-radius: 18px;
    border: 1px solid rgba(255, 255, 255, 0.08);
  }
  .icon {
    position: relative;
    width: 52px;
    height: 52px;
    border-radius: 14px;
    border: none;
    font-size: 20px;
    font-weight: 600;
    color: white;
    background: rgba(255, 255, 255, 0.1);
    cursor: pointer;
    transition: transform 0.12s ease, background 0.12s ease;
  }
  .icon:hover {
    transform: translateY(-6px) scale(1.06);
    background: rgba(255, 255, 255, 0.2);
  }
  .icon.active {
    background: rgba(120, 170, 255, 0.35);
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
  .empty {
    color: rgba(255, 255, 255, 0.4);
    font-size: 13px;
    padding: 0 8px;
  }
</style>
