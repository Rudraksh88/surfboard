export const DESIGN_BASE = 50;

const finite = (value, fallback) => {
  const number = Number(value);
  return Number.isFinite(number) ? number : fallback;
};

export function dockGeometry(options = {}) {
  const requestedBase = finite(options.iconSize, DESIGN_BASE);
  const iconSize = requestedBase > 0 ? requestedBase : DESIGN_BASE;
  const metric = (name, designValue, minimum = 0) =>
    Math.max(minimum, Math.round(finite(options[name], designValue)));

  const indicatorSize = metric('indicatorSize', 4, 1);
  const indicatorBottomOffset = metric('indicatorBottomOffset', 6);
  const padY = metric('padY', 16);
  const padTop = options.padTop == null ? padY : metric('padTop', 16);
  const padBottom = options.padBottom == null ? padY : metric('padBottom', 16);

  return {
    base: iconSize,
    separatorWidth: metric('separatorWidth', 14, 1),
    tileGap: metric('tileGap', 18),
    padX: metric('padX', 16),
    padTop,
    padBottom,
    marginBottom: metric('marginBottom', 8),
    falloffRadius: metric('falloffRadius', 120, 1),
    tooltipGap: metric('tooltipGap', 6),
    indicatorSize,
    indicatorBottomOffset,
    indicatorGap: padBottom - indicatorBottomOffset - indicatorSize,
    indicatorBottom: indicatorBottomOffset - padBottom,
    plateHeight: iconSize + padTop + padBottom,
  };
}
