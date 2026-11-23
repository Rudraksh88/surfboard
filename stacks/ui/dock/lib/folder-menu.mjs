const LIMITS = [1, 5, 8, 10, 15, 20, 30, 50];

// Sort by, as macOS's Dock offers it; Date Modified is what folders showed
// before there was a choice, and what an unknown value reads as.
export const SORTS = [
  { value: 'name', label: 'Name' },
  { value: 'added', label: 'Date Added' },
  { value: 'modified', label: 'Date Modified' },
  { value: 'created', label: 'Date Created' },
  { value: 'kind', label: 'Kind' },
];

export function folderSort(g) {
  const sort = g.stack?.sort;
  return SORTS.some(option => option.value === sort) ? sort : 'modified';
}

export function sameFolderState(a, b) {
  return a.folder_path === b.folder_path
    && (a.stack?.view ?? 'fan') === (b.stack?.view ?? 'fan')
    && (a.stack?.limit ?? null) === (b.stack?.limit ?? null)
    && folderSort(a) === folderSort(b)
    && !!a.stack?.reversed === !!b.stack?.reversed;
}

// Each sort's two directions, natural first, named for what they give.
function directions(sort) {
  const dates = sort === 'added' || sort === 'modified' || sort === 'created';
  return dates ? ['Newest First', 'Oldest First'] : ['A to Z', 'Z to A'];
}

// `defaults`: Settings → Stacks → New folders, what "Default" means per view.
// `presentation`: Rename…, Change Icon… and their resets, beside Unpin.
export function folderMenuItems(g, defaults = {}, presentation = []) {
  const view = g.stack?.view === 'grid' ? 'grid' : 'fan';
  const defaultLimit = view === 'grid' ? (defaults.grid_limit ?? 50) : (defaults.fan_limit ?? 8);
  const limit = g.stack?.limit ?? null;
  const counts = [...new Set([...LIMITS, ...(Number.isInteger(limit) && limit >= 1 && limit <= 50 ? [limit] : [])])]
    .sort((a, b) => a - b);
  const sort = folderSort(g);
  const reversed = !!g.stack?.reversed;
  const [natural, reverse] = directions(sort);
  return [
    { type: 'header', label: g.name, icon: g.icon },
    { id: 'folder:stack', label: view === 'grid' ? 'Open Grid' : 'Open Fan' },
    // The host names the file manager here (launcher::name_file_manager_in_menu).
    { id: 'folder:open', label: 'Open in File Manager' },
    { type: 'sep' },
    { type: 'section', label: 'Sort by' },
    ...SORTS.map(option => ({
      id: `folder:sort:${option.value}`, label: option.label, radio: 'folder-sort', checked: sort === option.value,
    })),
    { type: 'sep' },
    { id: 'folder:order:natural', label: natural, radio: 'folder-order', checked: !reversed },
    { id: 'folder:order:reversed', label: reverse, radio: 'folder-order', checked: reversed },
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
    ...presentation,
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
  } else if (SORTS.some(option => action === `folder:sort:${option.value}`)) {
    change = { setting: 'sort', value: action.slice('folder:sort:'.length) };
  } else if (action === 'folder:order:natural' || action === 'folder:order:reversed') {
    change = { setting: 'reversed', value: action === 'folder:order:reversed' };
  } else return null;
  return { type: 'stacksettings', id: pin.id, change };
}
