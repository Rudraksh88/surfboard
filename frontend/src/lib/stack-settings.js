// Settings → Stacks (docs/stacks-settings.md).

export const SELECTION_OPTIONS = [
  { value: 'white', label: 'White' },
  { value: 'system', label: 'System accent' },
  { value: 'custom', label: 'Custom' },
];

// The Grid's own glass rows compare against the baseline's glass: its own
// copy, or the dock plate it matched.
export function gridGlassBaseline(baselineStacks, baselinePlate) {
  return baselineStacks?.grid?.glass ?? baselinePlate;
}

// Match dock plate is on while the Grid has no glass of its own.
export function matchesPlate(grid) {
  return grid?.glass == null;
}

// Video size limits offered in Settings, in megabytes (10^6 bytes); the host
// stores null for no limit, which the pop-up names 'none'. A limit set by
// hand elsewhere (a preset, config.json) joins the list so it shows as is.
const VIDEO_LIMITS = [100, 250, 500, 1000, 2000, 5000, 10000];

export function formatMegabytes(mb) {
  if (mb >= 1000 && mb % 1000 === 0) return `${mb / 1000} GB`;
  if (mb >= 1000) return `${(mb / 1000).toFixed(1)} GB`;
  return `${mb} MB`;
}

export function videoLimitKey(mb) {
  return mb == null ? 'none' : mb;
}

export function videoLimitValue(key) {
  return key === 'none' ? null : key;
}

export function videoLimitOptions(current) {
  const limits = current != null && !VIDEO_LIMITS.includes(current)
    ? [...VIDEO_LIMITS, current].sort((a, b) => a - b)
    : VIDEO_LIMITS;
  return [...limits.map((mb) => ({ value: mb, label: formatMegabytes(mb) })), { value: 'none', label: 'No limit' }];
}

export const VIEW_OPTIONS = [
  { value: 'fan', label: 'Fan' },
  { value: 'grid', label: 'Grid' },
];

// The folder menu's Sort by choices, from the dock's own menu logic.
export { SORTS as SORT_OPTIONS } from '../../../stacks/ui/dock/lib/folder-menu.mjs';

// Preview cache budgets in MiB; a size set by hand joins the list.
const CACHE_SIZES = [32, 64, 128, 256, 512, 1024, 2048, 4096];

export function formatMebibytes(mib) {
  return mib >= 1024 ? `${+(mib / 1024).toFixed(1)} GiB` : `${mib} MiB`;
}

export function cacheSizeOptions(current) {
  const sizes = Number.isInteger(current) && !CACHE_SIZES.includes(current)
    ? [...CACHE_SIZES, current].sort((a, b) => a - b)
    : CACHE_SIZES;
  return sizes.map((mib) => ({ value: mib, label: formatMebibytes(mib) }));
}

// About 16 previews per MiB (the adapter's PREVIEWS_PER_MIB).
export function cachedPreviews(mib) {
  return mib * 16;
}
