// Where Settings' in-window overlays open, in window coordinates (the page's
// viewport): the pop-up menu (PopupButton.svelte), the colour picker
// (ColorPicker.svelte) and the tooltip (tooltip.js). Rects are
// { x, y, width, height }; the window is { width, height }.

export const MENU_ITEM_HEIGHT = 24;
export const MENU_PAD = 5;
export const PICKER_WIDTH = 278;
export const PICKER_HEIGHT = 306;
const PICKER_GAP = 7;
const EDGE = 8;

// macOS pop-up: the selected item sits over the button. The menu is as wide
// as its widest item (at least the button + 22) and is kept on-screen.
export function menuPlacement(button, selected, count, menuWidth, view) {
  const index = Math.max(0, selected);
  const height = count * MENU_ITEM_HEIGHT + 2 * MENU_PAD + 2;
  const selectedTop = button.y + (button.height - MENU_ITEM_HEIGHT) / 2 - MENU_PAD - index * MENU_ITEM_HEIGHT;
  const y = Math.max(EDGE, Math.min(selectedTop, view.height - height - EDGE));
  // shifted left so the item text (past the checkmark gutter) lines up with
  // the button's text
  const width = Math.max(menuWidth, button.width + 22);
  const x = Math.max(EDGE, Math.min(Math.max(EDGE, button.x - 11), view.width - width - EDGE));
  return { x: x, y: y, width: width, height: height };
}

// Below the colour well, right-aligned with it; above when it would not fit.
export function pickerPlacement(button, view) {
  const x = Math.max(EDGE, Math.min(button.x + button.width - PICKER_WIDTH, view.width - PICKER_WIDTH - EDGE));
  const below = button.y + button.height + PICKER_GAP;
  const above = button.y - PICKER_HEIGHT - PICKER_GAP;
  const opensAbove = below + PICKER_HEIGHT > view.height - EDGE;
  const y = opensAbove
    ? Math.max(EDGE, above)
    : Math.min(below, view.height - PICKER_HEIGHT - EDGE);
  return { x: x, y: y, above: opensAbove };
}

// Centred under the target (or above it), flipped when it would spill out of
// the window, kept 6 px inside its sides; whole px as the page rounds.
export function tooltipPlacement(target, bubble, view, above) {
  let x = target.x + target.width / 2 - bubble.width / 2;
  let y = above ? target.y - bubble.height - 8 : target.y + target.height + 6;
  if (!above && y + bubble.height > view.height - 6) y = target.y - bubble.height - 6;
  if (above && y < 6) y = target.y + target.height + 6;
  x = Math.max(6, Math.min(x, view.width - bubble.width - 6));
  return { x: Math.round(x), y: Math.round(y) };
}
