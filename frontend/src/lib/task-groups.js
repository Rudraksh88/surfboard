export function buildTaskGroups(tasks, pins, appMeta) {
  const windowsByPin = new Map();
  const unmatched = new Map();
  const pinIds = new Set(pins.map((pin) => pin.id));
  const defaultPinByAppId = new Map(
    pins.filter((pin) => pin.app_id).map((pin) => [pin.app_id, pin.id]),
  );

  for (const task of tasks) {
    if (!task.app_id) continue;
    // `undefined` supports frontend HMR against an older host. Current hosts
    // always send either a stable pin id or null.
    const assigned = task.matched_pin_id === undefined
      ? defaultPinByAppId.get(task.app_id) ?? null
      : task.matched_pin_id;
    const pinId = assigned && pinIds.has(assigned) ? assigned : null;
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
