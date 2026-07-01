<script>
  // Svelte -> Rust bridge (host injects window.webkit.messageHandlers.dock)
  const toRust = (msg) =>
    window.webkit?.messageHandlers?.dock?.postMessage(JSON.stringify(msg));

  // placeholder items until M2 feeds live windows from Rust
  let items = $state(['Files', 'Terminal', 'Browser', 'Settings']);

  function launch(name) {
    toRust({ type: 'launch', name });
  }
</script>

<div class="dock">
  {#each items as name}
    <button class="icon" title={name} onclick={() => launch(name)}>
      {name[0]}
    </button>
  {/each}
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
</style>
