// The glass traffic lights (TrafficLights.qml, the dock's Glass outline
// style): the KustomSierraBreeze decoration's Glass highlights
// (drawMacSierraButtonFace / macGlass in breezebutton.cpp), as
// scripts/glassgen.py bakes them for renderers without plus-lighter. Each
// light is a stack of filled circles: a linear base, radial blooms and edge
// lights. The generator's three looks come from two amounts here, `hover`
// and `press` (0..1), so the light eases between them: hover 1 is its hover
// art, press 1 its pressed art, both 0 its idle art (glass-lights.test.mjs
// holds the port to the generator's SVGs).
//
// Geometry is the generator's 14 x 14 box (radius 7); a layer is
// { kind: 'linear', y1, y2, stops } or { kind: 'radial', cx, cy, r, stops },
// stops [{ offset, color: [r, g, b], alpha }].

const R = 7.0;
const C = 7.0;

// constants copied from breezebutton.cpp, through glassgen.py
const GLOW_EDGE = [0.486, 0.438, 0.0, 0.518]; // offset, width, minimumWidth px, falloff
const RIM_EDGE = [0.568, 0.165, 2.31, 0.73];
const MUTED_RIM_EDGE = [0.343, 0.2915, 0.0, 2.237];
const MUTED_RIM_PEAK_EDGE = [2.309, 0.1364, 0.0, 0.475];
const GLOW_STRENGTH = 0.348;
const RIM_LIGHT = 0.339;
const MUTED_RIM_STRENGTH = 0.375;
const MUTED_RIM_PEAK_STRENGTH = 0.33;
const HOVER_LIGHT = 0.16;
const PRESS_SHADE = 0.08;
const MUTED_HOVER_LIGHT = 0.47;
const MUTED_PRESS_SHADE = 0.25;
const MUTED_OPACITY = 0.2;
const MUTED_TOP = 0.85;
const MUTED_BOTTOM = 0.575;
const BLOOM_OFFSET = 0.692;
const BLOOM_RADIUS = 0.771;
const BLOOM_CORE = 0.452;
export const STOPS = 8;

const PALETTE = { // top, bottom, bloom, glow
  red: [[253, 68, 56], [233, 80, 72], [231, 94, 87], [183, 168, 164]],
  yellow: [[255, 159, 5], [246, 197, 0], [243, 196, 29], [162, 198, 26]],
  green: [[0, 183, 0], [19, 178, 0], [71, 187, 43], [255, 206, 127]],
};

// The generator writes colours as rounded, clamped bytes.
const byte = (v) => Math.max(0, Math.min(255, Math.round(v)));
const rgb = (c) => c.map(byte);

// fillMacGlassEdgeLight(): centre offset*R below (above) the circle's,
// radius R(1 + offset), band width max(width*R, minimumWidth device px).
function edgeBand(edge, deviceRadius) {
  const [offset, width, minPx] = edge;
  let w = width * R;
  if (minPx > 0) w = Math.max(w, (minPx * R) / deviceRadius);
  return { offset, w, lr: R * (1 + offset) };
}

function edgeLayer(edge, deviceRadius, mirrored, color, alpha) {
  const { offset, w, lr } = edgeBand(edge, deviceRadius);
  const falloff = edge[3];
  const start = Math.max(0, 1 - w / lr);
  const stops = [];
  for (let i = 0; i <= STOPS; i++) {
    stops.push({ offset: start + ((1 - start) * i) / STOPS, color: rgb(color), alpha: alpha * Math.pow(i / STOPS, falloff) });
  }
  return { kind: 'radial', cx: C, cy: C + (mirrored ? -offset : offset) * R, r: lr, stops };
}

// An edge light's strength (0..1) at a point, for baking.
function edgeAlpha(edge, deviceRadius, mirrored, x, y) {
  const { offset, w, lr } = edgeBand(edge, deviceRadius);
  const cy = C + (mirrored ? -offset : offset) * R;
  const d = Math.hypot(x - C, y - cy);
  const t = (d - (lr - w)) / w;
  return Math.pow(Math.max(0, Math.min(1, t)), edge[3]);
}

const over = (c, layer, a) => c.map((ci, i) => ci * (1 - a) + layer[i] * a);

// A coloured light: hue 'red' | 'yellow' | 'green'. Hover light and press
// shade sit between the glow and the rims; baked, they fold into the colours
// of the layers beneath (white added to each, then scaled for the shade).
// Pressed is the press art whatever the hover: the generator's press has no
// hover light.
export function activeLayers(hue, hover, press, deviceRadius) {
  const [top, bottom, bloom, glow] = PALETTE[hue];
  const add = HOVER_LIGHT * 255 * hover * (1 - press);
  const mul = 1 - PRESS_SHADE * press;
  const lit = (c) => c.map((v) => Math.min(255, v + add));
  const adj = (c) => lit(c).map((v) => v * mul);
  const layers = [
    { kind: 'linear', y1: 0, y2: 14, stops: [{ offset: 0, color: rgb(adj(top)), alpha: 1 }, { offset: 1, color: rgb(adj(bottom)), alpha: 1 }] },
    { kind: 'radial', cx: C, cy: C + BLOOM_OFFSET * R, r: BLOOM_RADIUS * R,
      stops: [{ offset: 0, color: rgb(adj(bloom)), alpha: 1 }, { offset: BLOOM_CORE, color: rgb(adj(bloom)), alpha: 1 },
              { offset: 1, color: rgb(adj(bloom)), alpha: 0 }] },
    edgeLayer(GLOW_EDGE, deviceRadius, false, adj(glow), GLOW_STRENGTH),
  ];
  // Rims: plus-lighter adds 255*a*RIM_LIGHT to the colour beneath; laying
  // (beneath + 255*RIM_LIGHT) over it at alpha a matches that wherever no
  // channel clips. "Beneath" is the stack at the rim's centre.
  for (const [mirrored, y] of [[false, 0.25], [true, 13.75]]) {
    let c = lit(mirrored ? bottom : top);
    if (!mirrored) c = over(c, lit(glow), GLOW_STRENGTH * edgeAlpha(GLOW_EDGE, deviceRadius, false, 7, y));
    else c = lit(bloom);
    c = c.map((v) => v * mul);
    layers.push(edgeLayer(RIM_EDGE, deviceRadius, mirrored, c.map((v) => v + 255 * RIM_LIGHT), 1.0));
  }
  return layers;
}

// The inactive window's muted white glass (whiteTint()): white at the muted
// opacity, rims laid over it.
export function mutedLayers(hover, press, deviceRadius) {
  const scale = 1 + MUTED_HOVER_LIGHT * hover * (1 - press) - MUTED_PRESS_SHADE * press;
  const o = MUTED_OPACITY * scale;
  const white = [255, 255, 255];
  const layers = [{ kind: 'linear', y1: 0, y2: 14,
                    stops: [{ offset: 0, color: white, alpha: o * MUTED_TOP }, { offset: 1, color: white, alpha: o * MUTED_BOTTOM }] }];
  for (const [edge, strength] of [[MUTED_RIM_EDGE, MUTED_RIM_STRENGTH], [MUTED_RIM_PEAK_EDGE, MUTED_RIM_PEAK_STRENGTH]]) {
    for (const mirrored of [false, true]) layers.push(edgeLayer(edge, deviceRadius, mirrored, white, strength));
  }
  return layers;
}

// The layer's stops padded to STOPS + 1 (the last repeated), for a fixed set
// of QML GradientStops.
export function paddedStops(stops) {
  const out = stops.slice(0, STOPS + 1);
  while (out.length < STOPS + 1) out.push(out[out.length - 1]);
  return out;
}
