<script>
  const send = (message) =>
    window.webkit?.messageHandlers?.settings?.postMessage(JSON.stringify(message));

  let snapshot = $state(null);
  const surface = $derived(snapshot?.config?.surfaces);
  const revision = $derived(snapshot?.revision ?? 0);
  const shellRadius = $derived(snapshot?.settings_surface?.radius ?? 20);

  window.__settings = {
    applySnapshot: (next) => {
      snapshot = next && typeof next === 'object' ? next : null;
    },
  };

  $effect(() => send({ type: 'ready' }));

  const sections = [
    { id: 'appearance', label: 'Appearance', icon: 'M12 3a9 9 0 1 0 0 18V3Zm0 2.2v13.6a6.8 6.8 0 0 1 0-13.6Z' },
    { id: 'layout', label: 'Layout', icon: 'M4 4h6v7H4V4Zm10 0h6v4h-6V4Zm0 8h6v8h-6v-8ZM4 15h6v5H4v-5Z' },
    { id: 'behavior', label: 'Behavior', icon: 'M5 7h8v2H5V7Zm12 0h2v2h-2V7ZM5 15h2v2H5v-2Zm6 0h8v2h-8v-2ZM13 5h4v6h-4V5ZM7 13h4v6H7v-6Z' },
    { id: 'previews', label: 'Window previews', icon: 'M4 5h16v12H4V5Zm2 2v8h12V7H6Zm3 12h6v2H9v-2Z' },
    { id: 'files', label: 'Files and menus', icon: 'M3 6h7l2 2h9v11H3V6Zm2 4v7h14v-7H5Z' },
    { id: 'advanced', label: 'Advanced', icon: 'M12 2l1.2 4.1L17 8l-3.8 1.9L12 14l-1.2-4.1L7 8l3.8-1.9L12 2Zm6 10 .8 2.7L21 16l-2.2 1.3L18 20l-.8-2.7L15 16l2.2-1.3L18 12ZM5 13l.9 3.1L9 18l-3.1 1.9L5 23l-.9-3.1L1 18l3.1-1.9L5 13Z' },
  ];

  const number = (value, digits = 1) =>
    Number.isFinite(Number(value)) ? Number(value).toFixed(digits).replace(/\.0$/, '') : '—';

  function close() {
    send({ type: 'close' });
  }

  function keydown(event) {
    if (event.key === 'Escape') close();
  }
</script>

<svelte:window onkeydown={keydown} />

<main
  class="settings-shell"
  style={`--settings-surface-radius: ${shellRadius}px`}
  aria-label="svelte-dock Settings"
>
  <aside class="sidebar">
    <div class="window-chrome" aria-hidden="true">
      <span class="window-dot close-dot"></span>
      <span class="window-dot minimize-dot"></span>
      <span class="window-dot neutral-dot"></span>
    </div>

    <div class="brand">
      <span class="brand-glyph" aria-hidden="true"><i></i><i></i><i></i><i></i></span>
      <span class="brand-name">svelte<span>dock</span></span>
    </div>

    <nav aria-label="Settings sections">
      {#each sections as section, index}
        <button
          class:active={index === 0}
          disabled={index !== 0}
          title={index === 0 ? '' : 'Coming in the next slices'}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={section.icon}></path></svg>
          <span>{section.label}</span>
          {#if index === 0}<i aria-hidden="true"></i>{/if}
        </button>
      {/each}
    </nav>

    <div class="sidebar-footer">
      <div class="sync-beacon" class:connected={snapshot !== null}><i></i><span></span></div>
      <div>
        <strong>{snapshot ? 'Dock connected' : 'Connecting'}</strong>
        <small>{snapshot ? `Live revision ${revision}` : 'Waiting for host'}</small>
      </div>
    </div>
  </aside>

  <section class="content">
    <header class="topbar">
      <div class="title-block">
        <p>Dock preferences <span>/</span> Appearance</p>
        <h1>Surface studio</h1>
      </div>
      <div class="top-actions">
        <span class="status-chip"><i></i> Live preview</span>
        <button class="close" onclick={close} aria-label="Close Settings" title="Close (Esc)">
          <svg viewBox="0 0 20 20" aria-hidden="true"><path d="m5.5 5.5 9 9m0-9-9 9"></path></svg>
        </button>
      </div>
    </header>

    <div class="studio-layout">
      <section class="surface-stage" aria-label="Live surface preview">
        <div class="stage-heading">
          <div>
            <span class="kicker">LIVE COMPOSITOR PREVIEW</span>
            <h2>Glass, shaped precisely.</h2>
          </div>
          <span class="renderer-pill"><i></i> SDF</span>
        </div>

        <div class="preview-field" aria-hidden="true">
          <span class="aura aura-one"></span>
          <span class="aura aura-two"></span>
          <div class="tooltip-demo"><span>Appearance</span><i></i></div>
          <div class="dock-demo">
            <span class="demo-app blue"></span>
            <span class="demo-app violet"></span>
            <span class="demo-app coral"></span>
            <span class="demo-divider"></span>
            <span class="demo-app smoke"></span>
          </div>
        </div>

        <div class="contract-state">
          <div class="contract-icon">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 12c0-4.4 3.6-8 8-8s8 3.6 8 8-3.6 8-8 8-8-3.6-8-8Zm3.2 0a4.8 4.8 0 1 0 9.6 0 4.8 4.8 0 0 0-9.6 0Z"></path></svg>
          </div>
          <div>
            <strong>One canonical surface contract</strong>
            <small>Cairo geometry and Better Blur are reading the same normalized state.</small>
          </div>
          <span class="verified"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="m3 8 3 3 7-7"></path></svg> Synced</span>
        </div>
      </section>

      <aside class="surface-inspector" aria-label="Current surface values">
        <div class="inspector-heading">
          <div><h3>Surfaces</h3><p>Current normalized values</p></div>
          <button disabled aria-label="More surface actions">•••</button>
        </div>

        <article class="surface-card plate-card">
          <div class="card-top">
            <span class="surface-symbol"><i></i></span>
            <div><h4>Dock plate</h4><p>Cubic squircle</p></div>
            <span class="active-mark">Active</span>
          </div>
          <div class="metric-grid">
            <div><small>Client radius</small><strong>{number(surface?.plate?.radius)}<i>px</i></strong></div>
            <div><small>Blur radius</small><strong>{number(surface?.plate?.blur_radius)}<i>px</i></strong></div>
            <div><small>Squircle K</small><strong>{number(surface?.plate?.k, 2)}</strong></div>
          </div>
          <span class="accent-line plate-line"></span>
        </article>

        <article class="surface-card tooltip-card">
          <div class="card-top">
            <span class="surface-symbol tooltip-symbol"><i></i></span>
            <div><h4>Tooltip</h4><p>Pointed cubic</p></div>
            <span class="active-mark">Active</span>
          </div>
          <div class="metric-grid tooltip-metrics">
            <div><small>Body radius</small><strong>{number(surface?.tooltip?.radius)}<i>px</i></strong></div>
            <div><small>Arrow</small><strong>{number(surface?.tooltip?.arrow_half)}<i>×</i>{number(surface?.tooltip?.arrow_height)}</strong></div>
            <div><small>AA feather</small><strong>{number(surface?.tooltip?.feather, 2)}</strong></div>
          </div>
          <span class="accent-line tooltip-line"></span>
        </article>

        <div class="coming-next">
          <span><i></i></span>
          <div><strong>Controls are next</strong><small>Runtime editing will land on this contract.</small></div>
        </div>
      </aside>
    </div>
  </section>
</main>
