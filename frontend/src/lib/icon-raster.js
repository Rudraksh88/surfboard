// Device-pixel ladder for the tile icon rasters.
//
// A tile's canvas is a composited layer, so whatever is in its backing store is
// uploaded as a texture and every scale after that is a GPU bilinear sample.
// Bilinear takes four taps: minifying past ~1.2x drops source texels, and which
// ones it drops depends on the subpixel phase — which moves whenever the row
// does. That is what shimmers. So a tile never paints pixels finer than the size
// it is seen at; it paints the highest rung at or below it and lets the smooth
// direction (upsampling) do the rest.

// Rungs are this far apart. A tile paints from the rung at or BELOW its current
// size, so the only resample left is an upsample of at most this ratio — which is
// a little softness, and never aliasing. With worker resampling, tighter rungs
// trade cache memory for a smaller quality change when scrubbing stops and the
// exact-size refinement arrives. 1.06 halves the old 12% upsample gap.
export const RASTER_STEP = 1.06;

const finite = (value, fallback) => (Number.isFinite(Number(value)) ? Number(value) : fallback);

// Choose the resting CSS path by visible growth, not exact floating-point scale.
// Separate thresholds prevent hand tremor from repeatedly switching box sizes.
// Units are device pixels; the icon's actual geometry remains continuous.
export function restingRasterMode(wasResting, base, scale, dpr) {
  const growth = base * (scale - 1) * dpr;
  return growth <= (wasResting ? 1 : 0.5);
}

// A refined texture can survive slight growth, but must not remain oversized as
// an icon shrinks. Allow only the ladder's existing half-pixel rounding margin.
// At the resting size, require the resting raster even if neighbours still zoom.
export function keepRefinedRaster(refined, shown, restingPx) {
  if (refined == null) return false;
  if (shown <= restingPx + 0.5) return refined === restingPx;
  return refined <= shown + 0.5
    && shown - refined < Math.max(2.5, shown * 0.02);
}

/// Rebuild composited canvas layers after a magnification ends. WebKitGTK can
/// discard a canvas backing texture when `display: none` crosses its larger
/// layer-size path (notably just above 128 device pixels), so restoring display
/// alone is insufficient: explicitly damage/repaint every restored canvas too.
/// Kept here as a small, testable ordering contract around the engine workaround.
export function rebuildCanvasLayers(records, forceLayout, repaint) {
  const live = [...records].filter((rec) => rec?.node);
  for (const rec of live) rec.node.style.display = 'none';
  forceLayout();
  for (const rec of live) {
    rec.node.style.display = '';
    repaint(rec);
  }
}

/// Rungs (device px, ascending) from the resting icon size up to full zoom.
export function rasterLadder({ base, faceMax, dpr = 1, step = RASTER_STEP } = {}) {
  const scale = Math.max(1, Math.min(4, finite(dpr, 1)));
  const ratio = Math.max(1.05, finite(step, RASTER_STEP));
  const min = Math.max(8, Math.round(Math.max(1, finite(base, 1)) * scale));
  const max = Math.max(min, Math.round(Math.max(1, finite(faceMax, 1)) * scale));
  const rungs = [];
  for (let px = min; px < max; px = Math.max(px + 1, Math.round(px * ratio))) rungs.push(px);
  rungs.push(max);
  return rungs;
}

/// The rung to paint at for a magnification factor of `scale`: the highest rung
/// that still fits inside the icon's device-pixel size.
//
// Below, not above. A tile canvas is a composited layer, so the transform that
// sizes it is a GPU bilinear sample — four taps, phase-dependent — and handing it
// content FINER than the pixels it lands on is what makes thin strokes crawl while
// the row zooms. Coarser content only ever gets upsampled, which is smooth. Rest
// and full zoom sit exactly on a rung, so both of the states you can stare at are
// 1:1 and the softness only exists mid-ramp.
export function rasterRungFor(ladder, { base, scale = 1, dpr = 1 } = {}) {
  if (!ladder || ladder.length === 0) return 0;
  const want = Math.max(1, finite(base, 1)) * finite(scale, 1) * Math.max(1, finite(dpr, 1));
  let rung = ladder[0];
  for (const px of ladder) if (px <= want + 0.5) rung = px;
  return rung;
}

// --- area-average resample ---------------------------------------------------
//
// A canvas `drawImage` is ONE bilinear resample however far it shrinks — four
// taps — so 512 -> 120 in a single call reads about a fifth of the source and
// speckles every thin stroke. `imageSmoothingQuality: 'high'` does not change
// that in WebKit, and neither does createImageBitmap's `resizeQuality: 'high'`
// (byte-identical output). Measured against the engine's own <img> scaler at the
// same size and subpixel phase (RMSE over the rendered pixels, lower is closer):
//
//   one drawImage .................... 7.4
//   mip pyramid (<=2x per step) ...... 3.3
//   area average (this) .............. 1.9
//
// Every output pixel is the alpha-weighted mean of the source area it covers,
// with fractional coverage at the edges, done separably (rows, then columns).
// Colours are averaged premultiplied so transparent pixels cannot bleed their
// colour into an edge, then un-premultiplied at the end.

function axisWeights(from, to, footprint = 1) {
  const scale = from / to;
  const spread = Math.max(1, footprint);
  const spans = [];
  for (let i = 0; i < to; i++) {
    const centre = (i + 0.5) * scale;
    const start = Math.max(0, centre - (scale * spread) / 2);
    const end = Math.min(from, centre + (scale * spread) / 2);
    const first = Math.floor(start);
    const last = Math.min(from - 1, Math.ceil(end) - 1);
    const w = [];
    for (let s = first; s <= last; s++) {
      const cover = Math.min(end, s + 1) - Math.max(start, s);
      if (cover > 0) w.push(cover);
    }
    spans.push({ first, weights: w });
  }
  return spans;
}

/// Area-average `src` (RGBA bytes, `sw` x `sh`) into a new Uint8ClampedArray of
/// `dw` x `dh`. Widening is allowed but pointless — use the GPU for that.
///
/// `footprint` widens each output pixel's averaging window by that factor while
/// keeping the output size — i.e. band-limit the result for a grid COARSER than
/// the one it is stored on. That is the fractional-scale case: WebKitGTK rasters
/// at devicePixelRatio 2 but a 1.5x output only shows 3 of every 4 of those
/// pixels (GTK composites the page down), so a mip stored on the device grid
/// must not carry detail finer than the output grid or that downscale speckles
/// it. footprint = deviceScale / outputScale (1 when the grids agree, and the
/// window is the classic area-average).
export function areaResample(src, sw, sh, dw, dh, footprint = 1) {
  const cols = axisWeights(sw, dw, footprint);
  const rows = axisWeights(sh, dh, footprint);
  // pass 1: horizontal, into premultiplied floats (rows stay at source height)
  const mid = new Float32Array(sh * dw * 4);
  for (let y = 0; y < sh; y++) {
    const srow = y * sw * 4;
    const mrow = y * dw * 4;
    for (let x = 0; x < dw; x++) {
      const { first, weights } = cols[x];
      let r = 0, g = 0, b = 0, a = 0, total = 0;
      for (let k = 0; k < weights.length; k++) {
        const i = srow + (first + k) * 4;
        const w = weights[k];
        const alpha = src[i + 3] / 255;
        r += src[i] * alpha * w;
        g += src[i + 1] * alpha * w;
        b += src[i + 2] * alpha * w;
        a += src[i + 3] * w;
        total += w;
      }
      const o = mrow + x * 4;
      mid[o] = r / total;
      mid[o + 1] = g / total;
      mid[o + 2] = b / total;
      mid[o + 3] = a / total;
    }
  }
  // pass 2: vertical, un-premultiplying on the way out
  const out = new Uint8ClampedArray(dw * dh * 4);
  for (let y = 0; y < dh; y++) {
    const { first, weights } = rows[y];
    for (let x = 0; x < dw; x++) {
      let r = 0, g = 0, b = 0, a = 0, total = 0;
      for (let k = 0; k < weights.length; k++) {
        const i = ((first + k) * dw + x) * 4;
        const w = weights[k];
        r += mid[i] * w;
        g += mid[i + 1] * w;
        b += mid[i + 2] * w;
        a += mid[i + 3] * w;
        total += w;
      }
      const alpha = a / total;
      const o = (y * dw + x) * 4;
      const k = alpha > 0 ? 255 / alpha : 0;
      out[o] = (r / total) * k;
      out[o + 1] = (g / total) * k;
      out[o + 2] = (b / total) * k;
      out[o + 3] = alpha;
    }
  }
  return out;
}
