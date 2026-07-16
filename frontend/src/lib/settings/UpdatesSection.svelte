<script>
  import Copy from '@lucide/svelte/icons/copy';
  import Check from '@lucide/svelte/icons/check';
  import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';
  import ToggleRow from './ToggleRow.svelte';
  import wallUrl from '../../assets/outline-wall.webp';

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
    <!-- app icon: the same wallpaper + frosted plate the outline picker
         thumbnails use, in a macOS icon squircle -->
    <span class="app-icon">
      <svg viewBox="0 0 76 76" aria-hidden="true">
        <defs>
          <clipPath id="upd-plate-clip">
            <rect x="10" y="49" width="56" height="16" rx="6" />
          </clipPath>
          <filter id="upd-plate-blur" x="-20%" y="-20%" width="140%" height="140%">
            <feGaussianBlur stdDeviation="4" />
          </filter>
          <linearGradient id="upd-glass-fade" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stop-color="#e4e4ea" stop-opacity="0.16" />
            <stop offset="0.35" stop-color="#e4e4ea" stop-opacity="0" />
            <stop offset="0.65" stop-color="#e4e4ea" stop-opacity="0" />
            <stop offset="1" stop-color="#e4e4ea" stop-opacity="0.16" />
          </linearGradient>
          <linearGradient id="upd-glass-edge" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stop-color="#cfcfd4" stop-opacity="0.75" />
            <stop offset="0.18" stop-color="#cfcfd4" stop-opacity="0" />
            <stop offset="0.82" stop-color="#cfcfd4" stop-opacity="0" />
            <stop offset="1" stop-color="#cfcfd4" stop-opacity="0.75" />
          </linearGradient>
        </defs>
        <image href={wallUrl} width="76" height="76" preserveAspectRatio="xMidYMid slice" />
        <g clip-path="url(#upd-plate-clip)">
          <image
            href={wallUrl}
            width="76"
            height="76"
            preserveAspectRatio="xMidYMid slice"
            filter="url(#upd-plate-blur)"
          />
        </g>
        <rect x="10" y="49" width="56" height="16" rx="6" fill="rgba(16, 16, 16, 0.35)" stroke="rgba(0, 0, 0, 0.5)" stroke-width="1" />
        <rect x="10.5" y="49.5" width="55" height="15" rx="5.5" fill="url(#upd-glass-fade)" />
        <rect x="10.5" y="49.5" width="55" height="15" rx="5.5" fill="none" stroke="url(#upd-glass-edge)" stroke-width="1" />
        <g fill="rgba(255, 255, 255, 0.26)">
          <rect x="15" y="53" width="8" height="8" rx="2.4" />
          <rect x="27" y="53" width="8" height="8" rx="2.4" />
          <rect x="39" y="53" width="8" height="8" rx="2.4" />
          <rect x="51" y="53" width="8" height="8" rx="2.4" />
        </g>
      </svg>
    </span>
    <span class="app-name">blade</span>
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
          <small>blade {VERSION} · built from source</small>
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
    <section class="group" aria-label="About blade">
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
    position: relative;
    width: 76px;
    height: 76px;
    margin-bottom: 9px;
    border-radius: 17px;
    overflow: hidden;
    box-shadow: 0 10px 26px rgba(0, 0, 0, 0.38), 0 1px 3px rgba(0, 0, 0, 0.3);
  }
  .app-icon svg { display: block; width: 100%; height: 100%; }
  .app-icon::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.12);
    pointer-events: none;
  }
  /* sidebar wordmark treatment, hero-sized */
  .app-name {
    display: inline-block;
    color: transparent;
    background: linear-gradient(to bottom, #fff 0%, rgba(255, 255, 255, 0.2) 100%);
    background-clip: text;
    -webkit-background-clip: text;
    -webkit-text-fill-color: transparent;
    font-family: var(--font-display);
    font-size: 21px;
    font-weight: 600;
    line-height: 1.2;
    letter-spacing: -0.038em;
  }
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
