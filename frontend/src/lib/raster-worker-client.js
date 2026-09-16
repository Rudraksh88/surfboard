// Sources live as long as the dock's master-icon cache. Each master crosses the
// worker boundary once; subsequent requests only send a size and footprint.
export function createRasterWorkerClient(worker) {
  const sources = new WeakMap();
  const pending = new Map();
  let nextId = 0;
  let nextSource = 0;
  let failure = null;
  worker.onmessage = ({ data }) => {
    const request = pending.get(data.id);
    if (!request) return;
    pending.delete(data.id);
    if (data.error) request.reject(new Error(data.error));
    else request.resolve(data.pixels);
  };
  worker.onerror = () => {
    failure = new Error('Icon raster worker failed');
    for (const request of pending.values()) request.reject(failure);
    pending.clear();
    worker.terminate();
  };
  return (master, readPixels, px, footprint) => {
    if (failure) return Promise.reject(failure);
    return new Promise((resolve, reject) => {
      let sourceId = sources.get(master);
      const source = sourceId == null ? readPixels() : null;
      if (sourceId == null) sourceId = ++nextSource;
      const id = ++nextId;
      pending.set(id, { resolve, reject });
      try {
        worker.postMessage({ id, sourceId, pixels: source?.data,
          width: source?.width, height: source?.height, px, footprint });
        sources.set(master, sourceId);
      } catch (error) {
        pending.delete(id);
        reject(error);
      }
    });
  };
}
