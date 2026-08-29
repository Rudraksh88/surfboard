<script>
  import Check from '@lucide/svelte/icons/check';
  import Trash from '@lucide/svelte/icons/trash';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import ArrowDownLeft from '@lucide/svelte/icons/arrow-down-left';
  import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
  import { fade } from 'svelte/transition';
  import { tip } from './tooltip.js';
  import ToggleRow from './ToggleRow.svelte';
  import { presetSubtitle } from '../preset-label.js';

  let {
    /// One row each: `{ name, saved_ms, version }`. A preset's settings live in
    /// its file and the page never needs them.
    presets = [],
    presetsDir = '',
    activePreset = null,
    changed = false,
    notice = null,
    onsavepreset,
    onloadpreset,
    ondeletepreset,
    onloaddefaults,
    onexportpreset,
    onimportpreset,
    onrescanpresets,
  } = $props();

  let presetName = $state('');
  // Sharing a dock layout is always an explicit per-window choice. Reopening
  // Settings returns this to off; it is not appearance state or preset state.
  let includePins = $state(false);

  // Middle elision: CSS can only ellipsize an end, so the line is split into a
  // head that shrinks and a tail that never does. The tail is the file name —
  // the half of a path worth keeping when there isn't room for both.
  const noticeParts = $derived.by(() => {
    const text = notice?.text ?? '';
    const cut = text.lastIndexOf('/');
    // The separator rides with the tail, so a cut line reads ".../<name>"
    // rather than running the ellipsis straight into the file name.
    return cut < 0
      ? { head: text, tail: '' }
      : { head: text.slice(0, cut), tail: text.slice(cut) };
  });

  function save() {
    const name = presetName.trim();
    if (!name) return;
    onsavepreset(name);
    presetName = '';
  }
</script>

<div class="section-column">
  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Current baseline</h2></div>
    </header>
    <section class="group" aria-label="Current preset baseline">
      <div class="baseline-row">
        <span class="row-copy">
          <strong>{activePreset ?? 'Factory defaults'}</strong>
          <small>{changed ? 'Current settings contain changes' : 'Current settings match this baseline'}</small>
        </span>
        <span class="baseline-mark">
          {#if changed}
            <i class="changed-dot" aria-hidden="true" in:fade={{ duration: 150 }} out:fade={{ duration: 200 }}></i>
          {:else}
            <span class="match-icon" in:fade={{ duration: 150 }} out:fade={{ duration: 200 }}><Check aria-hidden="true" /></span>
          {/if}
        </span>
        <button class="push-button" onclick={() => onexportpreset(null, includePins)} use:tip={'Write the settings the dock is running right now to a file'}>
          <ArrowUpRight aria-hidden="true" />
          Export…
        </button>
        <button class="push-button" onclick={onloaddefaults}>
          <RotateCcw aria-hidden="true" />
          Restore defaults
        </button>
      </div>
    </section>
    <p class="group-footnote">Loading a preset makes it the baseline used by the blue changed-value dots. Factory defaults become the baseline after restoring defaults.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Export options</h2></div>
    </header>
    <section class="group" aria-label="Preset export options">
      <ToggleRow
        label="Include pins"
        hint="Embed a portable copy of the dock layout in exported files"
        checked={includePins}
        onchange={(value) => { includePins = value; }}
      />
    </section>
    <p class="group-footnote">Off by default. Local-file and oversized icon overrides stay on this computer; importing pin-bearing files asks whether to merge or replace.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title"><h2>Save current settings</h2></div>
    </header>
    <section class="group" aria-label="Save current settings as preset">
      <form class="save-row" onsubmit={(event) => { event.preventDefault(); save(); }}>
        <div class="text-field">
          <input bind:value={presetName} maxlength="48" placeholder="Preset name" aria-label="Preset name" />
        </div>
        <button class="push-button" type="submit" disabled={!presetName.trim()}>Save preset</button>
      </form>
    </section>
    <p class="group-footnote">Saving with an existing name replaces that preset and captures all dock appearance, layout, behavior, preview, and menu settings.</p>
  </div>

  <div class="group-block">
    <header class="group-head">
      <div class="group-title">
        <h2>Saved presets</h2>
        <span class="preset-count">{presets.length}</span>
      </div>
      <span class="head-actions">
        <button class="ghost-button" onclick={onrescanpresets} use:tip={'Re-read the presets folder'} aria-label="Re-read the presets folder">
          <RefreshCw aria-hidden="true" />
        </button>
        <button class="push-button" onclick={onimportpreset}>
          <ArrowDownLeft aria-hidden="true" />
          Import preset…
        </button>
      </span>
    </header>
    <section class="group" aria-label="Saved presets">
      {#each presets as preset (preset.name)}
        {@const active = preset.name === activePreset}
        <div class="preset-row" class:active>
          <span class="preset-mark" aria-hidden="true">
            {#if active}<Check />{/if}
          </span>
          <span class="row-copy">
            <strong>{preset.name}</strong>
            <!-- For the active preset the live question is whether it still
                 matches; for the others it is where they came from. -->
            <small>{active
              ? (changed ? 'Active · modified' : 'Active')
              : presetSubtitle(preset)}</small>
          </span>
          <button class="push-button" disabled={active && !changed} onclick={() => onloadpreset(preset.name)}>Load</button>
          <button class="icon-button" aria-label={`Export ${preset.name}`} use:tip={`Export “${preset.name}” to a file`} onclick={() => onexportpreset(preset.name, includePins)}>
            <ArrowUpRight aria-hidden="true" />
          </button>
          <button class="icon-button danger" aria-label={`Delete ${preset.name}`} onclick={() => ondeletepreset(preset.name)}>
            <Trash aria-hidden="true" />
          </button>
        </div>
      {:else}
        <div class="empty-state">No saved presets yet</div>
      {/each}
    </section>
    <p class="group-footnote">
      An imported preset only joins this list — your current settings and the baseline stay as they are until you load it.
      {#if presetsDir}Each one is a file in <code>{presetsDir}</code>, so dropping a preset in that folder installs it.{/if}
    </p>
    {#if notice}
      <p class="notice" class:error={notice.tone === 'error'} use:tip={notice.text} in:fade={{ duration: 150 }} out:fade={{ duration: 250 }}>
        <span class="notice-head">{noticeParts.head}</span><span class="notice-tail">{noticeParts.tail}</span>
      </p>
    {/if}
  </div>
</div>

<style>
  .baseline-row, .preset-row {
    min-height: 48px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 10px;
    padding: 7px 12px 7px 14px;
  }
  .baseline-row { grid-template-columns: minmax(0, 1fr) auto auto auto; }
  .preset-row { grid-template-columns: 18px minmax(0, 1fr) auto 26px 26px; }
  :global(.group > *) + .preset-row { border-top: 1px solid var(--hairline); }
  .preset-row.active { background: rgba(90, 200, 250, 0.035); }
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
  small { color: var(--ink); font-size: 11px; line-height: 14px; }
  .match-icon { width: 14px; height: 14px; display: grid; place-items: center; color: #35c759; }
  .match-icon :global(svg) { width: 14px; height: 14px; stroke-width: 2.2; }
  .preset-mark { width: 16px; height: 16px; display: grid; place-items: center; color: #5ac8fa; }
  .preset-mark :global(svg) { width: 13px; height: 13px; stroke-width: 2.2; }
  /* Reads as part of the heading, one shade back: same size and weight. */
  .preset-count { color: var(--ink-lo); font-size: 13px; font-weight: 600; }
  .head-actions { display: flex; align-items: center; gap: 4px; }
  code {
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: 10.5px;
    color: var(--ink);
  }

  .save-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px;
    padding: 10px 12px 10px 14px;
  }
  .text-field {
    height: 26px;
    display: flex;
    align-items: center;
    padding: 0 8px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: var(--control-radius);
    background: var(--field-bg);
    box-shadow: inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
  }
  .text-field:focus-within {
    border-color: var(--accent-line);
    box-shadow: 0 0 0 3px var(--accent-soft), inset 0 1px 1.5px rgba(0, 0, 0, 0.18);
  }
  .text-field input {
    min-width: 0;
    width: 100%;
    border: 0;
    outline: 0;
    color: var(--ink-hi);
    background: transparent;
    font-family: var(--font-ui);
    font-size: 12px;
  }
  .text-field input::placeholder { color: var(--ink-lo); }
  .push-button, .icon-button {
    height: 26px;
    border: 0;
    border-radius: var(--control-radius);
    color: var(--ink-hi);
    background: var(--control-bg);
    box-shadow: inset 0 0.5px 0 rgba(255, 255, 255, 0.08), 0 0.5px 1.5px rgba(0, 0, 0, 0.18);
    font-size: 12px;
    font-weight: 510;
    cursor: default;
  }
  .push-button { display: flex; align-items: center; justify-content: center; gap: 6px; padding: 0 11px; }
  .push-button :global(svg) { width: 12px; height: 12px; }
  .push-button:hover:not(:disabled), .icon-button:hover:not(:disabled) { background: rgba(255, 255, 255, 0.14); }
  .push-button:disabled { opacity: 0.42; }

  /* Fixed slot so the dot↔check swap on the baseline row never shifts layout */
  .baseline-mark { position: relative; width: 16px; height: 16px; display: grid; place-items: center; }
  .baseline-mark > * { grid-area: 1 / 1; }
  .icon-button { width: 26px; display: grid; place-items: center; padding: 0; }
  .icon-button :global(svg) { width: 13px; height: 13px; }
  .icon-button.danger:hover { color: #ff696e; background: rgba(255, 92, 96, 0.12); }
  .empty-state { min-height: 54px; display: grid; place-items: center; color: var(--ink-lo); font-size: 12px; }

  /* One shared result line for the answers with no dialog to land in: a
     finished export or import, an unreadable file, a payload that is not ours.
     It sits below the footnote, on the same inset, as the last line of the
     section — so however long it runs, nothing above it moves. */
  .notice {
    display: flex;
    /* Grid items size to min-content by default, and the tail is nowrap —
       without this the line would widen the whole 580px column (and push the
       group's own header off the right edge) instead of eliding. */
    min-width: 0;
    overflow: hidden;
    margin: 4px 0 0;
    padding: 0 3px;
    color: var(--ink);
    font-size: 11px;
    line-height: 1.45;
  }
  .notice.error { color: #ff8a8d; }
  .notice-head {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  /* The file name is what the user is looking for: it never shrinks. */
  .notice-tail { flex: 0 0 auto; white-space: nowrap; }
</style>
