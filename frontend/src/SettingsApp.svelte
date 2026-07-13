<script>
  const send = (message) =>
    window.webkit?.messageHandlers?.settings?.postMessage(JSON.stringify(message));

  let snapshot = $state(null);
  const surface = $derived(snapshot?.config?.surfaces);
  const revision = $derived(snapshot?.revision ?? 0);

  window.__settings = {
    applySnapshot: (next) => {
      snapshot = next && typeof next === 'object' ? next : null;
    },
  };

  $effect(() => send({ type: 'ready' }));

  const sections = [
    ['appearance', 'Appearance', '◐'],
    ['layout', 'Layout', '⊞'],
    ['behavior', 'Behavior', '↯'],
    ['previews', 'Window previews', '▣'],
    ['files', 'Files and menus', '⌘'],
    ['advanced', 'Advanced', '⌁'],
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

<main class="settings-shell" aria-label="svelte-dock Settings">
  <aside class="sidebar">
    <div class="brand">
      <span class="brand-mark" aria-hidden="true"><i></i><i></i><i></i></span>
      <span>
        <strong>svelte-dock</strong>
        <small>Settings</small>
      </span>
    </div>

    <nav aria-label="Settings sections">
      {#each sections as section, index}
        <button class:active={index === 0} disabled={index !== 0} title={index === 0 ? '' : 'Coming in the next slices'}>
          <span aria-hidden="true">{section[2]}</span>
          {section[1]}
        </button>
      {/each}
    </nav>

    <div class="sync-state" class:connected={snapshot !== null}>
      <span></span>
      <div>
        <strong>{snapshot ? 'Live sync connected' : 'Connecting…'}</strong>
        <small>{snapshot ? `State revision ${revision}` : 'Waiting for the dock host'}</small>
      </div>
    </div>
  </aside>

  <section class="content">
    <header>
      <div>
        <p>Surface appearance</p>
        <h1>Appearance</h1>
      </div>
      <button class="close" onclick={close} aria-label="Close Settings">×</button>
    </header>

    <div class="intro">
      <div>
        <span class="eyebrow">FOUNDATION ONLINE</span>
        <h2>One shape contract.<br />Every renderer.</h2>
        <p>
          The settings shell is reading the same normalized state used by Cairo and Better Blur.
          Interactive controls land in the next slice.
        </p>
      </div>
      <div class="shape-preview" aria-hidden="true">
        <div class="bubble"><span></span></div>
        <div class="plate"></div>
      </div>
    </div>

    <div class="section-heading">
      <div>
        <h3>Current surface contract</h3>
        <p>Read-only verification from the Rust settings store</p>
      </div>
      <span class="live-pill"><i></i> LIVE</span>
    </div>

    <div class="surface-grid">
      <article>
        <div class="card-title">
          <span class="card-icon plate-icon"></span>
          <div><h4>Dock plate</h4><p>Cubic squircle surface</p></div>
        </div>
        <dl>
          <div><dt>Client radius</dt><dd>{number(surface?.plate?.radius)} px</dd></div>
          <div><dt>Blur radius</dt><dd>{number(surface?.plate?.blur_radius)} px</dd></div>
          <div><dt>Squircle K</dt><dd>{number(surface?.plate?.k, 2)}</dd></div>
        </dl>
      </article>

      <article>
        <div class="card-title">
          <span class="card-icon tooltip-icon"></span>
          <div><h4>Tooltip</h4><p>Pointed cubic surface</p></div>
        </div>
        <dl>
          <div><dt>Body radius</dt><dd>{number(surface?.tooltip?.radius)} px</dd></div>
          <div><dt>Arrow</dt><dd>{number(surface?.tooltip?.arrow_half)} × {number(surface?.tooltip?.arrow_height)} px</dd></div>
          <div><dt>AA feather</dt><dd>{number(surface?.tooltip?.feather, 2)}</dd></div>
        </dl>
      </article>
    </div>
  </section>
</main>
