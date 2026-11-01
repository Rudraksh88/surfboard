// The window's own frame (src/settings_window.rs drag_handle/resize_edge):
// which presses move or resize the undecorated window. Edges are Qt::Edges
// bits, as startSystemResize takes them.

export const TOP = 1;
export const LEFT = 2;
export const RIGHT = 4;
export const BOTTOM = 8;

const EDGE = 7;
const CORNER = 13;
// The header band (the topbar's height: the section scroller's first group
// header carries a reset button just below it), less the traffic-light
// cluster and the overlay scrollbar's lane.
const HEADER_BOTTOM = 76;
const LIGHTS_RIGHT = 96;
const LIGHTS_BOTTOM = 52;
const SCROLLBAR_LANE = 20;

export function resizeEdges(x, y, width, height) {
  const cornerWest = x >= 0 && x < CORNER;
  const cornerEast = x <= width && x > width - CORNER;
  const cornerNorth = y >= 0 && y < CORNER;
  const cornerSouth = y <= height && y > height - CORNER;
  if (cornerNorth && cornerWest) return TOP | LEFT;
  if (cornerNorth && cornerEast) return TOP | RIGHT;
  if (cornerSouth && cornerWest) return BOTTOM | LEFT;
  if (cornerSouth && cornerEast) return BOTTOM | RIGHT;
  if (y >= 0 && y < EDGE) return TOP;
  if (y <= height && y > height - EDGE) return BOTTOM;
  if (x >= 0 && x < EDGE) return LEFT;
  if (x <= width && x > width - EDGE) return RIGHT;
  return 0;
}

export function dragHandle(x, y, width) {
  if (y < 0 || y >= HEADER_BOTTOM) return false;
  if (x < 0 || x >= width - SCROLLBAR_LANE) return false;
  return !(x < LIGHTS_RIGHT && y < LIGHTS_BOTTOM);
}

// Two header presses this close (ms) zoom; a system move swallows the
// toolkit's own double-click count.
export const DOUBLE_PRESS_MS = 400;
