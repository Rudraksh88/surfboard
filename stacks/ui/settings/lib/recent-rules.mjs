// Settings → Files and menus → Per-app Recent Files (FilesSection.svelte):
// which applications get a rule row, and the rule each one shows.

function has(map, key) {
  return !!map && Object.prototype.hasOwnProperty.call(map, key);
}

// The catalog, plus any app named by a rule or a baseline rule that the
// catalog lacks (named by its id, no icon), sorted by name as the page did.
export function ruleApplications(catalog, overrides, baselineOverrides) {
  const applications = new Map();
  for (const application of catalog || []) applications.set(application.app_id, application);
  for (const map of [overrides, baselineOverrides]) {
    for (const appId of Object.keys(map || {})) {
      if (!applications.has(appId)) applications.set(appId, { app_id: appId, name: appId, icon: null });
    }
  }
  return Array.from(applications.values()).sort((a, b) => a.name.localeCompare(b.name));
}

// The search: name or id, case-insensitive, trimmed; empty matches all.
export function matches(application, search) {
  const query = (search || '').trim().toLowerCase();
  return !query
    || application.name.toLowerCase().includes(query)
    || application.app_id.toLowerCase().includes(query);
}

// An app's rule: true, false, or null when it has none.
export function override(overrides, appId) {
  return has(overrides, appId) ? overrides[appId] : null;
}

// The rule as the pop-up's value, and back to the host's `enabled`.
export function overrideMode(overrides, appId) {
  const current = override(overrides, appId);
  return current === null ? 'auto' : current ? 'on' : 'off';
}

export function modeEnabled(mode) {
  return mode === 'auto' ? null : mode === 'on';
}

export const MODE_OPTIONS = [
  { value: 'auto', label: 'Automatic' },
  { value: 'on', label: 'Always on' },
  { value: 'off', label: 'Always off' },
];

export function rulesCount(overrides) {
  return Object.keys(overrides || {}).length;
}
