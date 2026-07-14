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
  const indicatorSize = metric('indicatorSize', 4, 1, 16);
  const padY = metric('padY', 16, 0, 64);
  const padTop = options.padTop == null ? padY : metric('padTop', 16, 0, 64);
  const padBottom =
    options.padBottom == null ? Math.max(4, padY) : metric('padBottom', 16, 4, 64);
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
    falloffRadius: metric('falloffRadius', 120, 1),
    tooltipGap: metric('tooltipGap', 6),
    indicatorSize,
    indicatorBottomOffset,
    indicatorGap: padBottom - indicatorBottomOffset - indicatorSize,
    indicatorBottom: indicatorBottomOffset - padBottom,
    plateHeight: iconSize + padTop + padBottom,
  };
}
