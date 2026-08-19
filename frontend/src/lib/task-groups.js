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

export function buildTaskGroups(tasks, pins, appMeta) {
  const windowsByPin = new Map();
  const unmatched = new Map();
  const pinIds = new Set(pins.map((pin) => pin.id));
  const defaultPinByAppId = new Map();
  for (const pin of pins) {
    if (pin.app_id && !pin.match_spec && !defaultPinByAppId.has(pin.app_id)) {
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

    let group = unmatched.get(task.app_id);
    if (!group) {
      const meta = appMeta[task.app_id];
      group = {
        app_id: task.app_id,
        name: meta?.name ?? task.app_id,
        icon: meta?.icon ?? null,
        desktop_actions: meta?.desktop_actions ?? [],
        is_file_manager: meta?.is_file_manager ?? false,
        single_main_window: meta?.single_main_window ?? false,
        windows: [],
      };
      unmatched.set(task.app_id, group);
    }
    group.windows.push(task);
  }

  const groups = pins.map((pin) => ({
    id: pin.id,
    kind: pin.kind,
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
  }));
  for (const group of unmatched.values()) groups.push({ ...group, pinned: false });
  return groups;
}
