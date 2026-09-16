// Run at most one raster build per idle turn. A timeout-backed idle callback
// may fire during animation, so admission also checks the live motion state.
export function createRasterWorkQueue(schedule, busy) {
  const jobs = [];
  let running = false;
  async function pump() {
    if (busy()) {
      schedule(pump);
      return;
    }
    const { work, resolve, reject } = jobs.shift();
    try {
      resolve(await work());
    } catch (error) {
      reject(error);
    }
    if (jobs.length) schedule(pump);
    else running = false;
  }
  return (work) => new Promise((resolve, reject) => {
    jobs.push({ work, resolve, reject });
    if (!running) {
      running = true;
      schedule(pump);
    }
  });
}
