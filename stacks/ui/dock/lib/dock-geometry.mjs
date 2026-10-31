import { maxZoomMass } from './zoom-envelope.mjs';

export const DESIGN_BASE = 50;

const finite = (value, fallback) => {
  const number = Number(value);
  return Number.isFinite(number) ? number : fallback;
};

export function dockGeometry(options = {}) {
  const metric = (name, designValue, minimum = 0, maximum = Number.POSITIVE_INFINITY) =>
    Math.max(minimum, Math.min(maximum, Math.round(finite(options[name], designValue))));

  const iconSize = metric('iconSize', DESIGN_BASE, 24, 96);
  const maxZoom = Math.max(1, Math.min(2.5, finite(options.maxZoom, 1.8)));
  const padY = metric('padY', 16, 0, 64);
  const padTop = options.padTop == null ? padY : metric('padTop', 16, 0, 64);
  const padBottom =
    options.padBottom == null ? Math.max(4, padY) : metric('padBottom', 16, 4, 64);
  const indicatorSize = metric('indicatorSize', 6, 2, Math.min(12, padBottom));
  const indicatorBottomOffset = metric(
    'indicatorBottomOffset',
    6,
    0,
    Math.max(0, padBottom - indicatorSize),
  );

  return {
    base: iconSize,
    maxZoom,
    zoomBump: maxZoom - 1,
    separatorWidth: metric('separatorWidth', 14, 1),
    tileGap: metric('tileGap', 20, 0, 48),
    padX: metric('padX', 16, 0, 64),
    padTop,
    padBottom,
    marginBottom: metric('marginBottom', 8, 0, 48),
    reservedTopClearance: metric('reservedTopClearance', 0, 0, 48),
    // Bounds mirror the host's normalize(): below ~40px the kernel is narrower than
    // one tile and only the hovered icon moves; past ~400 it spans most of a row and
    // the falloff stops reading as a curve.
    falloffRadius: metric('falloffRadius', 120, 40, 400),
    tooltipGap: metric('tooltipGap', 6),
    indicatorSize,
    indicatorBottomOffset,
    indicatorGap: padBottom - indicatorBottomOffset - indicatorSize,
    indicatorBottom: indicatorBottomOffset - padBottom,
    plateHeight: iconSize + padTop + padBottom,
  };
}

// Default launch bounce: preserve the tuned resting rise, adding half the zoom
// growth so magnified icons lift more without an oversized hop. Shared by the
// CSS pose and surface-clearance calculation.
export function launchBounceRise(scale = 1) {
  return 27 * (1 + (Math.max(1, finite(scale, 1)) - 1) * 0.5);
}

// Extra downward travel needed beyond the dock's own layout box before a live
// launch animation is guaranteed to stay below the screen edge. Launch bounces
// deliberately keep running while the dock is hidden, so the hidden rest must
// cover both sources of overflow above that box:
//
//   1. a maximally magnified face is taller than its resting slot;
//   2. the bounce wrapper rises above the face's already-overflowing top.
//
// Keep the peak terms synchronized with App.svelte's launch keyframes. Bounce A
// uses launchBounceRise; Elastic rises 30% and stretches 12% from a bottom origin;
// macOS rises 38%. Taking the largest variant makes changing the setting while
// hidden a geometry-only operation, with no animation or paint-state toggle.
export function hiddenLaunchBounceClearance(restingIconSize, maxIconSize) {
  const resting = Math.max(0, finite(restingIconSize, DESIGN_BASE));
  const maximum = Math.max(resting, finite(maxIconSize, resting));
  const magnificationOverflow = maximum - resting;
  const bounceOverflow = Math.max(
    30, // retain the existing minimum hidden clearance
    launchBounceRise(maximum / Math.max(1, resting)),
    maximum * (0.3 + 0.12),
    maximum * 0.38,
  );
  return Math.ceil(magnificationOverflow + bounceOverflow);
}

// Give an actively bouncing icon its hidden clearance over the same normalized
// progress as the dock slide. This is applied on the icon's own wrapper, not the
// dock: the plate, row, and non-bouncing icons keep their exact original travel,
// while the one icon that needs extra distance has no accelerated endpoint tail.
// The slide easing itself supplies the zero-velocity endpoints.
export function hiddenLaunchBounceOffset(slideProgress, clearance) {
  const progress = Math.max(0, Math.min(1, finite(slideProgress, 1)));
  const distance = Math.max(0, finite(clearance, 0));
  return distance * (1 - progress);
}

// Auto-fit: the largest icon size (<= the configured one) whose row still fits
// the screen WITH full magnification — so edge icons at max zoom stay on-screen
// no matter where the cursor sits. The magnified row is centre-anchored and its
// width is resting + base * bump * mass (see lib/zoom-envelope.js), so bounding
// the mass by maxZoomMass bounds the row for every cursor position. Each
// candidate size goes through dockGeometry() itself, so clamping and every
// derived metric stay in step with the real layout by construction. Sizes are
// integers on a small range; a descending scan beats assuming monotonicity.
export function fitIconSize(options = {}, fit = {}) {
  const configured = dockGeometry(options).base;
  const iconCount = Math.max(0, Math.round(finite(fit.iconCount, 0)));
  const separatorCount = Math.max(0, Math.round(finite(fit.separatorCount, 0)));
  const availableWidth = finite(fit.availableWidth, 0);
  const edgeMargin = Math.max(0, finite(fit.edgeMargin, 8));
  const tiles = iconCount + separatorCount;
  if (!(availableWidth > 0) || tiles === 0) return configured;

  const budget = availableWidth - 2 * edgeMargin;
  const fits = (size) => {
    // Object.assign, not spread: the QML dock's JS engine (Qt 6.11) has no object spread.
    const g = dockGeometry(Object.assign({}, options, { iconSize: size }));
    const rest =
      iconCount * g.base +
      separatorCount * g.separatorWidth +
      Math.max(0, tiles - 1) * g.tileGap;
    const mass = maxZoomMass(g.falloffRadius, g.base + g.tileGap, iconCount);
    return rest + g.base * g.zoomBump * mass + 2 * g.padX <= budget;
  };
  for (let size = configured; size > 24; size--) {
    if (fits(size)) return size;
  }
  return 24; // floor — a dock this crowded may overflow, accepted
}

// gtk-layer-shell places the work-area boundary at exclusive_zone + margin.
// Cancel the configured floating margin in the raw zone so topClearance=0
// means windows meet the plate's visible top, while the plate still floats.
export function dockExclusiveZone({
  restingHeight,
  bottomFill,
  floatingMargin,
  topClearance,
} = {}) {
  const height = Math.max(0, Math.ceil(finite(restingHeight, 0)));
  const fill = Math.max(0, Math.round(finite(bottomFill, 0)));
  const margin = Math.max(0, Math.round(finite(floatingMargin, 0)));
  const clearance = Math.max(0, Math.round(finite(topClearance, 0)));
  return Math.max(0, height + fill + clearance - margin);
}
