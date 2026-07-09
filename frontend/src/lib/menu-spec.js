// Pure composition of the native context-menu specs (docs/context-menu.md).
//
// The menu is a union of contributors: each section function takes the tile
// group (and, later, provider-fed data such as window state, MPRIS players,
// Places, Recent Files) and returns a flat item list — empty when it doesn't
// apply. `appMenuItems` stitches the non-empty sections together with
// separators. Keeping this out of App.svelte keeps composition testable and
// stops the menu code densifying as contributors grow; dispatching the picked
// id stays in App.svelte (`runMenuAction`), where the component state lives.
//
// Item shape (consumed by menu/main.cpp): { id, label } plus optional
// `disabled`, `checkable`/`checked`, `radio: '<group>'`, `dot`, and nested
// `items: [...]` for a submenu. `{ type: 'sep' }` and
// `{ type: 'header', label, icon }` are structural.

const normalizedMenuLabel = (label) => (label || '').trim().toLowerCase();

// Multi-window groups: one activate entry per window, active one dotted.
function windowsSection(g) {
  if (g.windows.length <= 1) return [];
  return g.windows.map((w) => ({
    id: `activate:${w.uuid}`,
    label: w.title || g.name,
    dot: Boolean(w.active),
  }));
}

// Launch verbs: New Window + .desktop Actions. An action whose label IS
// "New Window" replaces the built-in (launches what the app declares).
function launchSection(g) {
  if (!g.app_id) return [];
  const items = [];
  const desktopActions = g.desktop_actions ?? [];
  const hasDesktopNewWindow = desktopActions.some(
    (action) => normalizedMenuLabel(action.label) === 'new window',
  );
  if (!hasDesktopNewWindow) items.push({ id: 'newwindow', label: 'New Window' });
  for (const action of desktopActions) {
    items.push({ id: `desktopaction:${action.id}`, label: action.label });
  }
  return items;
}

// Dock-side pin management. Presentation overrides belong to a stable pin,
// not to transient running apps.
function pinSection(g) {
  const items = [];
  if (g.app_id) {
    items.push({ id: 'togglepin', label: g.pinned ? 'Unpin from Dock' : 'Pin to Dock' });
  }
  if (g.pinned && g.id) {
    items.push({ id: 'pin:rename', label: 'Rename…' });
    items.push({ id: 'pin:icon', label: 'Change Icon…' });
    if (g.name_override != null) items.push({ id: 'pin:reset-name', label: 'Reset Name' });
    if (g.icon_override != null) {
      if (g.icon_override.src !== 'dataurl') {
        items.push({ id: 'pin:reload-icon', label: 'Reload Icon' });
      }
      items.push({ id: 'pin:reset-icon', label: 'Reset Icon' });
    }
  }
  return items;
}

// Window controls + Move to Desktop (context-menu slice 2). Per-window
// sections, so single-window tiles only — multi-window groups keep bulk
// actions until the task-thumbnail popup gives per-window control
// (docs/context-menu.md, group-ambiguity decision).
function windowSection(g, ctx) {
  if (g.windows.length !== 1) return [];
  const w = g.windows[0];
  const items = [];

  const desktops = ctx?.desktops ?? [];
  if (w.vd_changeable && desktops.length > 0) {
    const sub = [
      { id: 'vd:all', label: 'All Desktops', checkable: true, checked: Boolean(w.on_all_desktops) },
      { type: 'sep' },
    ];
    for (let i = 0; i < desktops.length; i++) {
      const d = desktops[i];
      sub.push({
        id: `vd:${d.id}`,
        label: d.name || `Desktop ${i + 1}`,
        radio: 'vd',
        checked: !w.on_all_desktops && (w.desktops ?? []).includes(d.id),
      });
    }
    sub.push({ type: 'sep' });
    sub.push({ id: 'vd:new', label: 'New Desktop' });
    items.push({ label: 'Move to Desktop', items: sub });
  }

  // capability-gated like the plasmoid (IsMovable/IsResizable/...); states the
  // protocol always allows toggling (keep above/below) are never disabled
  items.push({
    label: 'More',
    items: [
      { id: 'win:move', label: 'Move', disabled: !w.movable },
      { id: 'win:resize', label: 'Resize', disabled: !w.resizable },
      { type: 'sep' },
      { id: 'win:maximize', label: 'Maximize', checkable: true, checked: Boolean(w.maximized), disabled: !w.maximizable },
      { id: 'win:minimize', label: 'Minimize', checkable: true, checked: Boolean(w.minimized), disabled: !w.minimizable },
      { id: 'win:fullscreen', label: 'Fullscreen', checkable: true, checked: Boolean(w.fullscreen), disabled: !w.fullscreenable },
      { type: 'sep' },
      { id: 'win:above', label: 'Keep Above Others', checkable: true, checked: Boolean(w.keep_above) },
      { id: 'win:below', label: 'Keep Below Others', checkable: true, checked: Boolean(w.keep_below) },
    ],
  });
  return items;
}

// Bulk window actions on the whole group.
function bulkSection(g) {
  if (!g.windows.length) return [];
  const hasMinimizableWindow = g.windows.some((w) => w.minimizable !== false);
  const hasClosableWindow = g.windows.some((w) => w.closeable !== false);
  return [
    { id: 'minimize', label: 'Minimize', disabled: !hasMinimizableWindow },
    { id: 'close', label: g.windows.length > 1 ? 'Close All' : 'Close', disabled: !hasClosableWindow },
  ];
}

// The per-tile (app icon) menu. Order matters and mirrors the KDE taskmanager
// where sections overlap: windows, [media — slice 3], launch, [places/recents —
// slices 4/5], pin management, window controls, bulk actions.
// `ctx` carries provider-fed data from App.svelte: { desktops }.
export function appMenuItems(g, ctx = {}) {
  const sections = [
    windowsSection(g),
    launchSection(g),
    pinSection(g),
    windowSection(g, ctx),
    bulkSection(g),
  ].filter((s) => s.length > 0);
  const items = [{ type: 'header', label: g.name, icon: g.icon }];
  sections.forEach((section, i) => {
    if (i > 0) items.push({ type: 'sep' });
    items.push(...section);
  });
  return items;
}

// ZPR-11: right-click on empty dock area — dock identity, a Settings stub for
// the future full UI (ZPR-8), and quick-access dev toggles.
export function dockMenuItems({ dockMode, debug, bounceVariant }) {
  return [
    { type: 'header', label: 'svelte-dock' },
    { type: 'sep' },
    { id: 'dock:addseparator', label: 'Add separator' }, // ZPR-26
    { id: 'dock:settings', label: 'Settings…', disabled: true }, // full UI = ZPR-8
    { type: 'sep' },
    { id: 'dock:mode:floating', label: 'Dock style: Floating', radio: 'dockstyle', checked: dockMode === 'floating' },
    { id: 'dock:mode:docked', label: 'Dock style: Docked', radio: 'dockstyle', checked: dockMode === 'docked' },
    { type: 'sep' },
    { id: 'dev:inspector', label: 'Web Inspector' },
    { id: 'dev:reload', label: 'Reload dock' },
    { id: 'dev:debug', label: 'Hit-bounds overlay', checkable: true, checked: debug },
    { id: 'dev:bounce:a', label: 'Launch bounce: double-hop', radio: 'bounce', checked: bounceVariant === 'a' },
    { id: 'dev:bounce:c', label: 'Launch bounce: squash & stretch', radio: 'bounce', checked: bounceVariant === 'c' },
  ];
}

// ZPR-26: right-click a separator pin.
export function separatorMenuItems() {
  return [{ id: 'sep:remove', label: 'Remove separator' }];
}
