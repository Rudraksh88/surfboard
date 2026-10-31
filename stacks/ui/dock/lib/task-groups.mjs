// Per-desktop window filter. Mirrors Rust's visibility::task_is_on_current_desktop:
// empty membership means "on every desktop" (protocol semantics), and an unknown
// current desktop fails open so a missing/absent desktop list never hides windows.
export function tasksOnCurrentDesktop(tasks, currentDesktopId) {
  if (!currentDesktopId) return tasks;
  const visible = tasks.filter(
    (w) => w.on_all_desktops || !w.desktops?.length || w.desktops.includes(currentDesktopId),
  );
  return visible.length === tasks.length ? tasks : visible;
}

// A launcher can legitimately open/focus a window owned by another pin. This
// happens through either the same live app id (Dolphin restoring a Trash tab)
// or a safe desktop-entry executable alias (kcm_bluetooth -> systemsettings).
// That owner satisfies the launch even though the clicked pin remains
// windowless, so its optimistic feedback must not run until timeout.
export function launchSatisfiedByRunningSibling(launched, groups) {
  if (!launched?.app_id || launched.windows?.length) return false;
  const launchExec = launched.launch_exec?.trim().toLowerCase();
  return groups.some(
    (group) => group !== launched
      && group.windows?.some((window) => {
        if (window.app_id === launched.app_id) return true;
        if (!launchExec) return false;
        const executable = (window.executable ?? '').split('/').pop().toLowerCase();
        return executable === launchExec
          || window.process_name?.toLowerCase() === launchExec;
      }),
  );
}

const isPlasmaShellTask = (task) =>
  task.app_id === 'org.kde.plasmashell' || task.app_id === 'plasmashell';

export function buildTaskGroups(tasks, pins, appMeta) {
  const windowsByPin = new Map();
  const unmatched = new Map();
  const pinIds = new Set(pins.filter((pin) => pin.kind === 'app').map((pin) => pin.id));
  const defaultPinByAppId = new Map();
  for (const pin of pins) {
    if (pin.kind === 'app' && pin.app_id && !pin.match_spec && !defaultPinByAppId.has(pin.app_id)) {
      defaultPinByAppId.set(pin.app_id, pin.id);
    }
  }

  for (const task of tasks) {
    if (!task.app_id) continue;
    // A missing or stale host assignment falls back only to a spec-less same-app
    // pin, mirroring Rust's implicit app-id matching. Explicit match specs stay
    // authoritative: if Rust did not match the window, it remains unmatched.
    const assigned = task.matched_pin_id;
    const pinId =
      (assigned && pinIds.has(assigned) ? assigned : null) ??
      defaultPinByAppId.get(task.app_id) ??
      null;
    if (pinId) {
      const windows = windowsByPin.get(pinId) ?? [];
      windows.push(task);
      windowsByPin.set(pinId, windows);
      continue;
    }

    // Switcher-visible Plasma configuration windows are independent settings
    // destinations hosted by one shell process, not multiple windows of one
    // logical app. Keep each unmatched window addressable by its own tile.
    const windowScoped = isPlasmaShellTask(task) && Boolean(task.uuid);
    const unmatchedKey = windowScoped ? `window:${task.uuid}` : task.app_id;
    let group = unmatched.get(unmatchedKey);
    if (!group) {
      const meta = appMeta[task.app_id];
      group = {
        app_id: task.app_id,
        name: windowScoped ? task.title?.trim() || meta?.name || task.app_id : meta?.name ?? task.app_id,
        icon: meta?.icon ?? null,
        desktop_actions: meta?.desktop_actions ?? [],
        is_file_manager: meta?.is_file_manager ?? false,
        single_main_window: meta?.single_main_window ?? false,
        render_key: windowScoped ? unmatchedKey : undefined,
        window_scoped: windowScoped,
        windows: [],
      };
      unmatched.set(unmatchedKey, group);
    }
    group.windows.push(task);
  }

  const groups = pins.map((pin) => ({
    id: pin.id,
    kind: pin.kind,
    folder_path: pin.folder_path,
    stack: pin.stack,
    app_id: pin.app_id,
    name: pin.name,
    icon: pin.icon,
    desktop_actions: pin.desktop_actions ?? [],
    is_file_manager: pin.is_file_manager ?? false,
    single_main_window: pin.single_main_window ?? false,
    windows: windowsByPin.get(pin.id) ?? [],
    pinned: true,
    name_override: pin.name_override,
    icon_override: pin.icon_override,
    icon_error: pin.icon_error,
    match_spec: pin.match_spec,
    launch_timeout_ms: pin.launch_timeout_ms,
    launch_exec: pin.launch_exec,
  }));
  // Object.assign, not spread: the QML dock's JS engine (Qt 6.11) has no object spread.
  for (const group of unmatched.values()) groups.push(Object.assign({}, group, { pinned: false }));
  return groups;
}
