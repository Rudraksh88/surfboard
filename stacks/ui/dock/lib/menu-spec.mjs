import { folderMenuItems } from './folder-menu.mjs';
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
// `items: [...]` for a submenu. `{ type: 'sep' }`,
// `{ type: 'header', label, icon }` (app-identity header) and
// `{ type: 'section', label }` (small subdued group subtitle) are structural.

const normalizedMenuLabel = (label) => (label || '').trim().toLowerCase();
const NON_LAUNCHING_ACTION_WORDS = new Set(['quit', 'exit', 'stop', 'terminate', 'kill']);
const SETTINGS_APP_ID = 'surfboard-settings-surface';
// QMenu's private arrow scroller is not reliable when the root QMenu is
// repurposed as a layer-shell toplevel. Keep every native submenu short enough
// to fit even on a modest display instead. Small groups stay flat; large ones
// are split into numbered pages, and the page list itself is recursively
// grouped if it ever grows beyond this bound.
const WINDOW_PAGE_SIZE = 12;

// Desktop actions are arbitrary commands, not necessarily alternate launch
// modes. Entries such as `quit`, `Quit Telegram`, or `app-exit` should still be
// dispatched when selected, but must not put a stopped tile into the optimistic
// launch state. Check both the stable action id and its human label: ids survive
// localization, while labels cover entries whose ids are opaque.
export function desktopActionUsesLaunchFeedback(action) {
  if (!action) return false;
  const words = `${action.id ?? ''} ${action.label ?? ''}`
    .toLowerCase()
    .split(/[^a-z0-9]+/)
    .filter(Boolean);
  return !words.some((word) => NON_LAUNCHING_ACTION_WORDS.has(word));
}

const windowRangeLabel = (start, end) =>
  start === end ? `Window ${start}` : `Windows ${start}–${end}`;

function pagedWindowActions(actions) {
  let nodes = [];
  for (let start = 0; start < actions.length; start += WINDOW_PAGE_SIZE) {
    const end = Math.min(actions.length, start + WINDOW_PAGE_SIZE);
    nodes.push({
      start: start + 1,
      end,
      item: {
        label: windowRangeLabel(start + 1, end),
        items: actions.slice(start, end),
      },
    });
  }

  while (nodes.length > WINDOW_PAGE_SIZE) {
    const grouped = [];
    for (let start = 0; start < nodes.length; start += WINDOW_PAGE_SIZE) {
      const group = nodes.slice(start, start + WINDOW_PAGE_SIZE);
      if (group.length === 1) {
        grouped.push(group[0]);
        continue;
      }
      const first = group[0];
      const last = group.at(-1);
      grouped.push({
        start: first.start,
        end: last.end,
        item: {
          label: windowRangeLabel(first.start, last.end),
          items: group.map((node) => node.item),
        },
      });
    }
    nodes = grouped;
  }

  return nodes.map((node) => node.item);
}

// Multi-window groups: one activate entry per window, active one dotted.
function windowsSection(g) {
  if (g.windows.length <= 1) return [];
  const actions = g.windows.map((w) => ({
    id: `activate:${w.uuid}`,
    label: w.title || g.name,
    dot: Boolean(w.active),
  }));
  return actions.length <= WINDOW_PAGE_SIZE ? actions : pagedWindowActions(actions);
}

// MPRIS media controls (context-menu slice 3). The host streams the live
// player list (setPlayers); matching mirrors the plasmoid's
// playerForLauncherUrl: DesktopEntry == app_id by case-insensitive stem,
// else player PID == any of the tile's window PIDs. One player per tile.
const mprisStem = (s) => {
  const base = (s || '').toLowerCase().split('/').pop();
  return base.endsWith('.desktop') ? base.slice(0, -'.desktop'.length) : base;
};

export function playerForTile(g, players) {
  const list = Array.isArray(players) ? players : [];
  const appStem = mprisStem(g.app_id);
  if (appStem) {
    const byEntry = list.find((p) => mprisStem(p.desktop_entry) === appStem);
    if (byEntry) return byEntry;
  }
  const pids = new Set(g.windows.map((w) => w.pid).filter(Boolean));
  return list.find((p) => p.pid && pids.has(p.pid)) ?? null;
}

// Previous / Play-Pause / Next (+ Stop only if CanStop), each gated on its
// Can* bit; Play vs Pause reflects PlaybackStatus at menu-open time. A player
// with CanControl=false declares all verbs meaningless -> no section.
function mediaSection(g, ctx) {
  if (g.window_scoped || ctx?.menuSettings?.media_controls === false) return [];
  const p = playerForTile(g, ctx?.players);
  if (!p || p.can_control === false) return [];
  const playing = p.status === 'Playing';
  const items = [
    { id: `mpris:previous:${p.bus_name}`, label: 'Previous Track', disabled: !p.can_go_previous },
    playing
      ? { id: `mpris:playpause:${p.bus_name}`, label: 'Pause', disabled: !p.can_pause }
      : { id: `mpris:playpause:${p.bus_name}`, label: 'Play', disabled: !p.can_play },
    { id: `mpris:next:${p.bus_name}`, label: 'Next Track', disabled: !p.can_go_next },
  ];
  if (p.can_stop) items.push({ id: `mpris:stop:${p.bus_name}`, label: 'Stop' });
  return items;
}

const opensWindows = (g) => !!g.app_id && g.app_id !== SETTINGS_APP_ID && !g.window_scoped;
const declaredNewWindow = (g) =>
  (g.desktop_actions ?? []).find((action) => normalizedMenuLabel(action.label) === 'new window');

// The command behind the tile's New Window menu verb (Shift+click runs it
// too): the .desktop action labelled New Window when the app declares one,
// else a plain launch. null when the tile offers no launch verbs.
export function newWindowCommand(g) {
  if (!g || !opensWindows(g)) return null;
  const action = declaredNewWindow(g);
  return action
    ? { type: 'launchaction', app_id: g.app_id, action: action.id }
    : { type: 'launch', app_id: g.app_id };
}

// Launch verbs: New Window + .desktop Actions. An action whose label IS
// "New Window" replaces the built-in (launches what the app declares).
function launchSection(g) {
  if (!opensWindows(g)) return [];
  const items = [];
  const desktopActions = g.desktop_actions ?? [];
  if (!declaredNewWindow(g)) {
    // SingleMainWindow=true entries have one main window and won't open
    // another; launching again focuses/raises it, so the verb is "Open".
    items.push({ id: 'newwindow', label: g.single_main_window ? 'Open' : 'New Window' });
  }
  for (const action of desktopActions) {
    // Object.assign, not spread: the QML dock loads this file too (Qt 6.11).
    items.push(Object.assign({
      id: `desktopaction:${action.id}`,
      label: action.label,
    }, action.icon ? { icon: action.icon } : {}));
  }
  return items;
}

// Places / Devices for file managers (context-menu slice 4). Gate: the tile's
// desktop entry declares FileManager in Categories (plasmoid rule; travels as
// g.is_file_manager with app meta). ctx.places is the host-pushed global list
// [{ group, label, icon, uri }] — xbel file order kept within each group.
const PLACE_GROUPS = [
  ['places', 'Places'],
  ['remote', 'Remote'],
  ['devices', 'Devices'],
];

function placesSection(g, ctx) {
  if (ctx?.menuSettings?.places_and_devices === false) return [];
  const list = Array.isArray(ctx?.places) ? ctx.places : [];
  if (!g.is_file_manager || !g.app_id || list.length === 0) return [];
  const sub = [];
  for (const [group, label] of PLACE_GROUPS) {
    const entries = list.filter((p) => p.group === group);
    if (!entries.length) continue;
    if (sub.length) sub.push({ type: 'sep' });
    sub.push({ type: 'section', label });
    for (const p of entries) {
      sub.push({ id: `place:${p.uri}`, label: p.label, icon: p.icon || undefined });
    }
  }
  return sub.length ? [{ label: 'Places', icon: 'folder', items: sub }] : [];
}

// Recent Files (context-menu slice 5). The neutral "Recents" heading remains
// correct for documents, directories, remote locations, and browser URLs.
function recentsSection(g, ctx) {
  const items = Array.isArray(ctx?.recents) ? ctx.recents : [];
  if (!g.app_id || g.window_scoped || items.length === 0) return [];
  return [
    {
      label: 'Recents',
      icon: 'document-open-recent',
      items: items.map((item) => Object.assign({
        id: `recent:${item.uri}`,
        label: item.label,
        icon: item.icon || undefined,
      }, item.detail ? { detail: item.detail } : {})),
    },
  ];
}

// A pinned tile's own name and icon (app and folder pins alike).
// Presentation overrides belong to a stable pin, not to transient running apps.
function presentationItems(g) {
  if (!g.pinned || !g.id) return [];
  const items = [
    { id: 'pin:rename', label: 'Rename…' },
    { id: 'pin:icon', label: 'Change Icon…' },
  ];
  if (g.name_override != null) items.push({ id: 'pin:reset-name', label: 'Reset Name' });
  if (g.icon_override != null) {
    if (g.icon_override.src !== 'dataurl') {
      items.push({ id: 'pin:reload-icon', label: 'Reload Icon' });
    }
    items.push({ id: 'pin:reset-icon', label: 'Reset Icon' });
  }
  return items;
}

// Dock-side pin management.
function pinSection(g) {
  const items = [];
  if (g.app_id && g.app_id !== SETTINGS_APP_ID && !g.window_scoped) {
    items.push({ id: 'togglepin', label: g.pinned ? 'Unpin from Dock' : 'Pin to Dock' });
  }
  return [...items, ...presentationItems(g)];
}

// Window controls, Desktops and Show in Activities (context-menu slice 2).
// Per-window sections, so single-window tiles only — multi-window groups keep
// bulk actions until the task-thumbnail popup gives per-window control
// (docs/context-menu.md, group-ambiguity decision).
function windowSection(g, ctx) {
  if (g.windows.length !== 1) return [];
  const w = g.windows[0];
  const items = [];

  // As KWin's titlebar menu: the desktops the window is on as checkboxes,
  // then a move to each (onto that one alone), then a new desktop to add it
  // to or move it to.
  const desktops = ctx?.desktops ?? [];
  if (w.vd_changeable && desktops.length > 0) {
    const onAll = Boolean(w.on_all_desktops);
    const on = new Set(onAll ? [] : w.desktops ?? []);
    const name = (d, i) => d.name || `Desktop ${i + 1}`;
    items.push({
      label: 'Desktops',
      items: [
        { id: 'vd:all', label: 'All Desktops', checkable: true, checked: onAll },
        { type: 'sep' },
        ...desktops.map((d, i) => ({ id: `vd:on:${d.id}`, label: name(d, i), checkable: true, checked: on.has(d.id) })),
        { type: 'sep' },
        ...desktops.map((d, i) => ({ id: `vd:to:${d.id}`, label: `Move to ${name(d, i)}` })),
        { type: 'sep' },
        { id: 'vd:addnew', label: 'Add to New Desktop' },
        { id: 'vd:movenew', label: 'Move to New Desktop' },
      ],
    });
  }

  // KWin's Show in Activities, there only while two or more are running: the
  // activities the window is on as checkboxes, then a move to each (onto that
  // one alone) but the one it is alone on already. A window on no activity is
  // on all of them.
  const activities = ctx?.activities ?? [];
  if (activities.length > 1) {
    const on = new Set(w.activities ?? []);
    const name = (a) => a.name || 'Activity';
    const moves = activities.filter((a) => !(on.size === 1 && on.has(a.id)));
    items.push({
      label: 'Show in Activities',
      items: [
        { id: 'act:all', label: 'All Activities', checkable: true, checked: on.size === 0 },
        { type: 'sep' },
        ...activities.map((a) => ({
          id: `act:on:${a.id}`,
          label: name(a),
          icon: a.icon || undefined,
          checkable: true,
          checked: on.has(a.id),
        })),
        ...(moves.length ? [{ type: 'sep' }] : []),
        ...moves.map((a) => ({ id: `act:to:${a.id}`, label: `Move to ${name(a)}` })),
      ],
    });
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
    {
      id: 'minimize',
      label: g.windows.length > 1 ? 'Minimize All' : 'Minimize',
      disabled: !hasMinimizableWindow,
    },
    { id: 'close', label: g.windows.length > 1 ? 'Close All' : 'Close', disabled: !hasClosableWindow },
  ];
}

// The per-tile (app icon) menu. Order matters and mirrors the KDE taskmanager
// where sections overlap: windows, media, launch, places, recents,
// pin management, window controls, bulk actions.
// `ctx` carries provider-fed data from App.svelte:
// { desktops, activities, players, places, recents, menuSettings, stackDefaults }.
export function appMenuItems(g, ctx = {}) {
  if (g.kind === 'folder') return folderMenuItems(g, ctx.stackDefaults, presentationItems(g));
  const sections = [
    windowsSection(g),
    mediaSection(g, ctx),
    launchSection(g),
    placesSection(g, ctx),
    recentsSection(g, ctx),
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

// ZPR-11 / ZPR-26: global dock actions. Right-clicking a separator opens this
// same menu with removal enabled; elsewhere the flat separator section stays
// visible but safely disables that context-only action.
export function dockMenuItems({
  dockMode,
  bounceVariant,
  recentFilesEnabled = true,
  thumbSingleWindow = false,
  removableSeparator = false,
  appIcon = '',
}) {
  return [
    // App-identity header (icon + name), macOS style: items follow directly,
    // no separator in between.
    { type: 'header', label: 'Surfboard', icon: appIcon },
    { id: 'dock:addseparator', label: 'Add Separator' },
    { id: 'sep:remove', label: 'Remove Separator', disabled: !removableSeparator },
    { type: 'sep' },
    { id: 'dock:recents', label: 'Show Recent Files', checkable: true, checked: recentFilesEnabled },
    { id: 'dock:thumbsingle', label: 'Show Previews for Single Windows', checkable: true, checked: thumbSingleWindow },
    { type: 'sep' },
    { type: 'section', label: 'Dock Style' },
    { id: 'dock:mode:floating', label: 'Floating', radio: 'dockstyle', checked: dockMode === 'floating' },
    { id: 'dock:mode:docked', label: 'Docked', radio: 'dockstyle', checked: dockMode === 'docked' },
    { type: 'sep' },
    { type: 'section', label: 'Launch Animation' },
    { id: 'dev:bounce:a', label: 'Bounce', radio: 'bounce', checked: bounceVariant === 'a' },
    { id: 'dev:bounce:c', label: 'Elastic', radio: 'bounce', checked: bounceVariant === 'c' },
    { id: 'dev:bounce:m', label: 'macOS', radio: 'bounce', checked: bounceVariant === 'm' },
    { type: 'sep' },
    { type: 'section', label: 'Manage' },
    { id: 'dev:reload', label: 'Reload Dock UI' },
    { id: 'dev:restart', label: 'Restart Surfboard' },
    { id: 'dev:quit', label: 'Quit Dock' },
    { type: 'sep' },
    { id: 'dock:settings', label: 'Settings…' },
  ];
}
