<script>
  // macOS detail row: label + optional subtitle left, secondary detail text
  // right (kit "Right Accessory: Label" row). Optional status light for
  // runtime diagnostics: ok | wait | error.
  let { label, hint = '', detail = '', status = null, mono = false } = $props();
</script>

<div class="detail-row">
  {#if status}<span class="status-light {status}" aria-hidden="true"></span>{/if}
  <div class="row-copy">
    <span class="row-label">{label}</span>
    {#if hint}<small>{hint}</small>{/if}
  </div>
  <span class="detail" class:mono>{detail}</span>
</div>

<style>
  .detail-row {
    min-height: 42px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
  }
  :global(.group > *) + .detail-row { border-top: 1px solid var(--hairline); }

  .row-copy { min-width: 0; flex: 1; display: grid; gap: 2px; }
  .row-label {
    color: var(--ink-hi);
    font-size: 13px;
    line-height: 16px;
    font-weight: 510;
    white-space: nowrap;
    overflow: hidden;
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
  .detail {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    color: var(--ink);
    font-size: 13px;
    font-weight: 510;
    text-align: right;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .detail.mono { font-family: var(--font-mono); font-size: 11.5px; font-weight: 600; font-feature-settings: 'zero'; letter-spacing: 0.03em; }
  .status-light { width: 7px; height: 7px; flex: 0 0 7px; border-radius: 50%; }
  .status-light.ok { background: #35c759; box-shadow: 0 0 6px rgba(53, 199, 89, 0.5); }
  .status-light.wait { background: #fac800; box-shadow: 0 0 6px rgba(250, 200, 0, 0.4); }
  .status-light.error { background: #ff5c60; box-shadow: 0 0 6px rgba(255, 92, 96, 0.5); }
</style>
