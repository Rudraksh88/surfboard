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
