export const DESIGN_BASE = 50;

export function dockGeometry(base = DESIGN_BASE, indicatorGapAtDesignSize = 6) {
  const requestedBase = Number(base);
  const iconSize = Number.isFinite(requestedBase) && requestedBase > 0 ? requestedBase : DESIGN_BASE;
  const requestedIndicatorGap = Number(indicatorGapAtDesignSize);
  const designIndicatorGap = Number.isFinite(requestedIndicatorGap) ? Math.max(0, requestedIndicatorGap) : 6;
  const scale = iconSize / DESIGN_BASE;
  const px = (value) => Math.round(value * scale);

  const indicatorSize = Math.max(1, px(4));
  const indicatorGap = px(designIndicatorGap);
  const indicatorEdgeClearance = Math.max(0, px(7));
  const padTop = Math.max(0, px(15));
  const padBottom = indicatorGap + indicatorSize + indicatorEdgeClearance;

  return {
    base: iconSize,
    separatorWidth: Math.max(1, px(14)),
    tileGap: Math.max(0, px(18)),
    padX: Math.max(0, px(16)),
    padTop,
    padBottom,
    marginBottom: Math.max(0, px(8)),
    falloffRadius: Math.max(1, px(120)),
    tooltipGap: Math.max(0, px(6)),
    indicatorSize,
    indicatorGap,
    indicatorEdgeClearance,
    indicatorBottom: -(indicatorGap + indicatorSize),
    plateHeight: iconSize + padTop + padBottom,
  };
}
