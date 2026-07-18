// One preview/commit/reset pipeline per settings page (docs/settings-ui-redesign.md).
// Preview patches are coalesced to one host message per animation frame; a commit
// folds any still-queued preview values into its patch so nothing is lost; reset
// drops queued work before asking the host to restore defaults.

const defaultSchedule = (callback) => globalThis.requestAnimationFrame(callback);
const defaultCancel = (id) => globalThis.cancelAnimationFrame(id);

function mergePath(base, path, value) {
  const [head, ...rest] = path;
  if (rest.length === 0) return { ...(base || {}), [head]: value };
  return { ...(base || {}), [head]: mergePath(base?.[head], rest, value) };
}

export function createPatchChannel(send, options) {
  const {
    previewType,
    commitType,
    resetType = null,
    schedule = defaultSchedule,
    cancel = defaultCancel,
  } = options;
  let pending = null;
  let queued = null;

  function cancelPending() {
    if (pending !== null) cancel(pending);
    pending = null;
  }

  // preview('radius', 32) or preview('plate', 'radius', 32) for grouped patches
  function preview(...args) {
    const value = args[args.length - 1];
    queued = mergePath(queued, args.slice(0, -1), value);
    if (pending !== null) return;
    pending = schedule(() => {
      pending = null;
      const patch = queued;
      queued = null;
      if (patch) send({ type: previewType, patch });
    });
  }

  function commit(...args) {
    cancelPending();
    const value = args[args.length - 1];
    const patch = mergePath(queued, args.slice(0, -1), value);
    queued = null;
    send({ type: commitType, patch });
  }

  // Commit a prebuilt multi-field patch in one message (per-group restore:
  // the fields of one settings group snapped back to their baseline values).
  function commitPatch(patch) {
    cancelPending();
    queued = null;
    send({ type: commitType, patch });
  }

  function reset(extra = {}) {
    cancelPending();
    queued = null;
    if (resetType) send({ type: resetType, ...extra });
  }

  return { preview, commit, commitPatch, reset };
}
