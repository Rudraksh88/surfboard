// Which settings differ from the baseline (the active preset), per sidebar
// section. Ported from frontend/src/lib/settings-baseline.js.
export function settingsEqual(left, right) {
  if (Object.is(left, right)) return true;
  if (typeof left !== typeof right || left === null || right === null) return false;
  if (Array.isArray(left) || Array.isArray(right)) {
    return Array.isArray(left)
      && Array.isArray(right)
      && left.length === right.length
      && left.every((value, index) => settingsEqual(value, right[index]));
  }
  if (typeof left !== 'object') return false;
  const leftKeys = Object.keys(left).sort();
  const rightKeys = Object.keys(right).sort();
  return leftKeys.length === rightKeys.length
    && leftKeys.every((key, index) => key === rightKeys[index] && settingsEqual(left[key], right[key]));
}

export function changedSections(config, baseline) {
  if (!config || !baseline) return {};
  const changes = {
    appearance: !settingsEqual(config.surfaces, baseline.surfaces),
    layout: !settingsEqual(config.layout, baseline.layout),
    behavior: config.dock_mode !== baseline.dock_mode
      || !settingsEqual(config.behavior, baseline.behavior),
    previews: config.thumb_single_window !== baseline.thumb_single_window
      || !settingsEqual(config.window_previews, baseline.window_previews),
    files: !settingsEqual(config.recent_files, baseline.recent_files)
      || !settingsEqual(config.menus, baseline.menus),
    stacks: !settingsEqual(config.stacks, baseline.stacks),
  };
  changes.presets = Object.values(changes).some(Boolean);
  return changes;
}
