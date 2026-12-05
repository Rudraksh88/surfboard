// The narrowest name tooltip that keeps its shape (Tooltip.qml). The
// tooltip helper (src/bin/surfboard-tooltip.rs, ArrowCurve) fits the arrow
// and its shoulders under the body's straight run, between the corners. A
// body too narrow for them squeezes the arrow (its half is capped at 0.22 of
// the body) and drops the shoulders, and a one- or two-letter name in a
// glass tooltip read as a circle with a spike. This keeps a straight run of
// the arrow's full width under the corners: half and shoulder each side,
// plus the helper's clearance. Without an arrow it keeps a run as long as
// the corner radius, so the body still reads as a pill.

// surfboard-tooltip.rs: ARROW_BODY_CLEARANCE, and the half's share of the body.
const ARROW_BODY_CLEARANCE = 2;
const ARROW_HALF_SHARE = 0.22;

// The helper's defaults (config.rs), for settings not received yet.
const DEFAULTS = { radius: 5, glass_radius: 12, arrow_height: 8, arrow_half: 6.3, shoulder: 4, inset: 1 };

const value = (shape, key) => {
  const v = shape ? shape[key] : undefined;
  return Math.max(0, Number.isFinite(v) ? v : DEFAULTS[key]);
};

// `shape`: the tooltip settings (surfaces.tooltip); `h`: the body box height
// sent with it. Returns a whole px width, insets included.
export function tooltipMinWidth(shape, h) {
  const inset = value(shape, 'inset');
  const arrowHeight = value(shape, 'arrow_height');
  const radius = shape && shape.outline_style === 'glass' ? value(shape, 'glass_radius') : value(shape, 'radius');
  // The helper's corner: the radius, at most half the body's height (the
  // window is the box plus the arrow rounded up, less the arrow and insets).
  const bodyHeight = Math.max(0, h + Math.ceil(arrowHeight) - arrowHeight - 2 * inset);
  const corner = Math.min(radius, bodyHeight / 2);
  let body;
  if (arrowHeight > 0) {
    const half = value(shape, 'arrow_half');
    const shoulder = value(shape, 'shoulder');
    body = Math.max(2 * (corner + half + shoulder + ARROW_BODY_CLEARANCE), half / ARROW_HALF_SHARE);
  } else {
    body = 3 * corner;
  }
  return Math.ceil(body + 2 * inset);
}
