import { areaResample } from './icon-raster.js';

const sources = new Map();
self.onmessage = ({ data: { id, sourceId, pixels, width, height, px, footprint } }) => {
  if (pixels) sources.set(sourceId, { pixels, width, height });
  try {
    const source = sources.get(sourceId);
    const result = areaResample(source.pixels, source.width, source.height, px, px, footprint);
    self.postMessage({ id, pixels: result }, [result.buffer]);
  } catch (error) {
    self.postMessage({ id, error: String(error) });
  }
};
