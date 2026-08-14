<script>
  import Copy from '@lucide/svelte/icons/copy';
  import Check from '@lucide/svelte/icons/check';
  import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';
  import Wordmark from './Wordmark.svelte';
  import appIconUrl from '../../assets/app-icon.png';

  // `status` is the host's UpdatesStatus probe (version, build stamp, source
  // tree git state) — null until the first probe lands after Ready.
  let { status = null, onopenurl = () => {}, oncheck = () => {} } = $props();

  const REPO_URL = 'https://github.com/Rudraksh88/rock';
  const DEV_URL = 'https://github.com/Rudraksh88';
  // Picked by the host's install probe. The source flow must never be shown
  // for a pacman install: install-desktop.sh's dev grants shadow the packaged
  // ones and quietly break it — hence the pacman default while status is
  // still loading.
  const UPDATE_COMMANDS = {
    pacman: 'git pull && cd packaging && makepkg -fi',
    source: 'git pull && cargo build --release && scripts/install-desktop.sh release',
  };
  const updateCommand = $derived(UPDATE_COMMANDS[status?.install] ?? UPDATE_COMMANDS.pacman);

  const stamp = (ms) =>
    ms
      ? new Intl.DateTimeFormat(undefined, {
          month: 'short',
          day: 'numeric',
          hour: '2-digit',
          minute: '2-digit',
          hour12: false,
        }).format(ms)
      : 'unknown';

  const source = $derived(status?.source ?? null);
  const dirtyNote = $derived(source?.dirty ? ' · uncommitted changes' : '');
  const statusTitle = $derived(
    !status
      ? 'Checking build status…'
      : source?.build_behind
        ? 'Update available from source'
        : source
          ? "You're up to date"
          : 'Built from source'
  );
  const statusHint = $derived(
    !status
      ? 'Comparing the running build with the source tree'
      : source?.build_behind
        ? `Source is at ${source.head_hash} · ${source.head_subject}${dirtyNote}`
        : source
          ? `Surfboard ${status.version} · source at ${source.head_hash}${dirtyNote}`
          : 'No source tree on this machine — update manually'
  );

  let checking = $state(false);
  $effect(() => {
    status; // any fresh probe result ends the transient checking state
    checking = false;
  });
  function check() {
    checking = true;
    oncheck();
  }

  let copied = $state(false);
  let copyTimer = null;

  async function copyCommand() {
    try {
      await navigator.clipboard.writeText(updateCommand);
    } catch {
      // WebKitGTK may reject the async clipboard outside a secure context
      const area = document.createElement('textarea');
      area.value = updateCommand;
      document.body.appendChild(area);
      area.select();
      document.execCommand('copy');
      area.remove();
    }
    copied = true;
    clearTimeout(copyTimer);
    copyTimer = setTimeout(() => (copied = false), 1600);
  }
</script>

<div class="section-column">
  <div class="about-hero">
    <!-- the app icon owns its squircle, rim, and margin; the drop-shadow
         filter follows its alpha so no container clip/frame is applied -->
    <span class="app-icon">
      <img src={appIconUrl} alt="" aria-hidden="true" />
    </span>
    <span class="app-name"><Wordmark height={15} /></span>
    <small class="app-version">
      Version {status?.version ?? '…'}
      <span class="tag">{status?.profile === 'debug' ? 'Dev build' : 'Stable'}</span>
    </small>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Software update</h2></div>
    </header>
    <section class="group" aria-label="Software update">
      <div class="update-row">
        <span class="row-copy">
          <strong>{statusTitle}</strong>
          <small>{statusHint}</small>
        </span>
        <button class="push-button" disabled={!status || checking} onclick={check}>
          {checking ? 'Checking…' : 'Check for Updates'}
        </button>
      </div>
      <div class="update-row">
        <span class="row-copy">
          <strong>This build</strong>
          <small>
            {status
              ? `${status.profile} · frontend ${status.frontend} · built ${stamp(status.built_ms)}`
              : '…'}
          </small>
        </span>
      </div>
      <div class="update-row">
        <span class="row-copy">
          <strong>Update from source</strong>
          <small><code>{updateCommand}</code></small>
        </span>
        <button class="push-button" onclick={copyCommand}>
          {#if copied}
            <span class="copied-icon"><Check aria-hidden="true" /></span>
            Copied
          {:else}
            <Copy aria-hidden="true" />
            Copy Command
          {/if}
        </button>
      </div>
    </section>
    <p class="group-footnote">Checks compare the running build with the local source tree — nothing touches the network, and the dock never runs privileged steps itself. {status?.install === 'source'
      ? 'The command above rebuilds the checkout and re-wires its desktop entries from your terminal.'
      : 'The command above rebuilds the package and installs it from your terminal.'}</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>About</h2></div>
    </header>
    <section class="group" aria-label="About Surfboard">
      <div class="update-row">
        <span class="row-copy">
          <strong>Rudraksh Tripathi</strong>
          <small>Design and development</small>
        </span>
        <button class="push-button" onclick={() => onopenurl(DEV_URL)}>
          <ArrowUpRight aria-hidden="true" />
          GitHub
        </button>
      </div>
      <div class="update-row">
        <span class="row-copy">
          <strong>Source code</strong>
          <small>github.com/Rudraksh88/rock</small>
        </span>
        <button class="push-button" onclick={() => onopenurl(REPO_URL)}>
          <ArrowUpRight aria-hidden="true" />
          Open
        </button>
      </div>
      <div class="update-row">
        <span class="row-copy">
          <strong>Report an issue</strong>
          <small>Bugs, papercuts and ideas</small>
        </span>
        <button class="push-button" onclick={() => onopenurl(`${REPO_URL}/issues/new`)}>
          <ArrowUpRight aria-hidden="true" />
          Open
        </button>
      </div>
    </section>
    <p class="group-footnote">Svelte · Rust · GTK4. Open source — issues and pull requests welcome.</p>
  </div>
</div>

<style>
  .about-hero {
    display: grid;
    justify-items: center;
    gap: 6px;
    padding: 16px 0 10px;
  }
  .app-icon {
    width: 76px;
    height: 76px;
    margin-bottom: 9px;
  }
  .app-icon img {
    display: block;
    width: 100%;
    height: 100%;
    filter: drop-shadow(0 10px 26px rgba(0, 0, 0, 0.38)) drop-shadow(0 1px 3px rgba(0, 0, 0, 0.3));
  }
  .app-name { display: flex; margin: 5px 0; }
  .app-version {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--ink);
    font-size: 11px;
    line-height: 14px;
  }
  .tag {
    padding: 1.5px 7px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.08);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.07);
    color: var(--ink);
    font-size: 9px;
    font-weight: 590;
    letter-spacing: 0.5px;
    text-transform: uppercase;
  }

  .update-row {
    min-height: 48px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    padding: 7px 12px 7px 14px;
  }
  :global(.group > *) + .update-row { border-top: 1px solid var(--hairline); }
  .row-copy { min-width: 0; display: grid; gap: 2px; }
  strong {
    overflow: hidden;
    color: var(--ink-hi);
    font-size: 13px;
    line-height: 16px;
    font-weight: 510;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  small {
    overflow: hidden;
    color: var(--ink);
    font-size: 11px;
    line-height: 14px;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  small code {
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: 10px;
    color: var(--ink);
  }

  .push-button {
    height: 26px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 0 11px;
    border: 0;
    border-radius: var(--control-radius);
    color: var(--ink-hi);
    background: var(--control-bg);
    box-shadow: inset 0 0.5px 0 rgba(255, 255, 255, 0.08), 0 0.5px 1.5px rgba(0, 0, 0, 0.18);
    font-size: 12px;
    font-weight: 510;
    cursor: default;
  }
  .push-button :global(svg) { width: 12px; height: 12px; }
  .push-button:hover:not(:disabled) { background: rgba(255, 255, 255, 0.14); }
  .push-button:disabled { opacity: 0.42; }
  .copied-icon { display: grid; place-items: center; color: #35c759; }
  .copied-icon :global(svg) { width: 12px; height: 12px; stroke-width: 2.4; }
</style>
