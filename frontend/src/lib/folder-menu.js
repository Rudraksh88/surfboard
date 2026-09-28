const LIMITS = [1, 5, 8, 10, 15, 20, 30, 50];

export function sameFolderState(a, b) {
  return a.folder_path === b.folder_path
    && (a.stack?.view ?? 'fan') === (b.stack?.view ?? 'fan')
    && (a.stack?.limit ?? null) === (b.stack?.limit ?? null);
}

// `defaults`: Settings → Stacks → New folders, what "Default" means per view.
export function folderMenuItems(g, defaults = {}) {
  const view = g.stack?.view === 'grid' ? 'grid' : 'fan';
  const defaultLimit = view === 'grid' ? (defaults.grid_limit ?? 50) : (defaults.fan_limit ?? 8);
  const limit = g.stack?.limit ?? null;
  const counts = [...new Set([...LIMITS, ...(Number.isInteger(limit) && limit >= 1 && limit <= 50 ? [limit] : [])])]
    .sort((a, b) => a - b);
  return [
    { type: 'header', label: g.name, icon: g.icon },
    { id: 'folder:stack', label: view === 'grid' ? 'Open Grid' : 'Open Fan' },
    { id: 'folder:open', label: 'Open in File Manager' },
    { type: 'sep' },
    { type: 'section', label: 'View as' },
    { id: 'folder:view:fan', label: 'Fan', radio: 'folder-view', checked: view === 'fan' },
    { id: 'folder:view:grid', label: 'Grid', radio: 'folder-view', checked: view === 'grid' },
    { label: 'Maximum items', items: [
      { id: 'folder:limit:default', label: `Default (${defaultLimit})`, radio: 'folder-limit', checked: limit === null },
      { type: 'sep' },
      ...counts.map(n => ({ id: `folder:limit:${n}`, label: String(n), radio: 'folder-limit', checked: limit === n })),
    ] },
    { type: 'sep' },
    { id: 'togglepin', label: 'Unpin' },
  ];
}

// Re-resolved stable pin identity is required; never send a stale menu's row.
export function folderPreferenceCommand(action, pin) {
  if (pin?.kind !== 'folder' || !pin.id) return null;
  let change;
  if (action === 'folder:view:fan' || action === 'folder:view:grid') {
    change = { setting: 'view', value: action.slice('folder:view:'.length) };
  } else if (action === 'folder:limit:default') {
    change = { setting: 'limit', value: null };
  } else if (/^folder:limit:([1-9]|[1-4][0-9]|50)$/.test(action)) {
    change = { setting: 'limit', value: Number(action.slice('folder:limit:'.length)) };
  } else return null;
  return { type: 'stacksettings', id: pin.id, change };
}
