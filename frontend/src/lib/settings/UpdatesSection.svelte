<script>
  import Copy from '@lucide/svelte/icons/copy';
  import Check from '@lucide/svelte/icons/check';
  import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';
  import ToggleRow from './ToggleRow.svelte';
  import Wordmark from './Wordmark.svelte';
  import appIconUrl from '../../assets/app-icon.png';

  let { onopenurl = () => {} } = $props();

  // Placeholder until the host reports a real version; pre-1.0 builds are
  // updated manually from the repository.
  const VERSION = '1.0.0';
  const REPO_URL = 'https://github.com/Rudraksh88/rock';
  const DEV_URL = 'https://github.com/Rudraksh88';
  const UPDATE_COMMAND = 'git pull && cargo build --release && scripts/install-desktop.sh release';

  let copied = $state(false);
  let copyTimer = null;

  async function copyCommand() {
    try {
      await navigator.clipboard.writeText(UPDATE_COMMAND);
    } catch {
      // WebKitGTK may reject the async clipboard outside a secure context
      const area = document.createElement('textarea');
      area.value = UPDATE_COMMAND;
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
    <!-- <small class="app-version">Version {VERSION} <span class="tag">Pre-release</span></small> -->
    <small class="app-version">Version {VERSION} <span class="tag">Stable</span></small>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Software update</h2></div>
    </header>
    <section class="group" aria-label="Software update">
      <div class="update-row">
        <span class="row-copy">
          <strong>You're up to date</strong>
          <small>Surfboard {VERSION} · built from source</small>
        </span>
        <button class="push-button" disabled>Check for Updates</button>
      </div>
      <div class="update-row">
        <span class="row-copy">
          <strong>Update from source</strong>
          <small><code>{UPDATE_COMMAND}</code></small>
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
      <ToggleRow label="Automatic updates" hint="Arrives with the release channel" checked={false} disabled />
    </section>
    <p class="group-footnote">Update checks and automatic updates switch on with the first tagged release. Until then, pull the repository and rebuild — the command above does the whole thing.</p>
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
