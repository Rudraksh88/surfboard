// One preview/commit/reset pipeline per settings page (docs/settings-ui-redesign.md).
// Preview patches are coalesced to one host message per frame; a commit folds
// any still-queued preview values into its patch so nothing is lost; reset
// drops queued work before asking the host to restore defaults.
//
// QML has no requestAnimationFrame: the window passes its frame clock as
// `schedule`/`cancel`. Qt 6.11's JS has no object spread.

function mergePath(base, path, value) {
  const head = path[0];
  const next = Object.assign({}, base || {});
  next[head] = path.length === 1 ? value : mergePath(base ? base[head] : undefined, path.slice(1), value);
  return next;
}

export function createPatchChannel(send, options) {
  const previewType = options.previewType;
  const commitType = options.commitType;
  const resetType = options.resetType || null;
  const schedule = options.schedule;
  const cancel = options.cancel;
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
      if (patch) send({ type: previewType, patch: patch });
    });
  }

  function commit(...args) {
    cancelPending();
    const value = args[args.length - 1];
    const patch = mergePath(queued, args.slice(0, -1), value);
    queued = null;
    send({ type: commitType, patch: patch });
  }

  // Commit a prebuilt multi-field patch in one message (per-group restore:
  // the fields of one settings group snapped back to their baseline values).
  function commitPatch(patch) {
    cancelPending();
    queued = null;
    send({ type: commitType, patch: patch });
  }

  function reset(extra) {
    cancelPending();
    queued = null;
    if (resetType) send(Object.assign({ type: resetType }, extra || {}));
  }

  return { preview: preview, commit: commit, commitPatch: commitPatch, reset: reset };
}
