// The dock's dots and separator in the Grid's subdued vibrancy
// (stacks/native/vibrant.frag): premultiplied grey `lift` at alpha
// lift / 15.4, light added to the backdrop instead of white painted over it.
// Over a backdrop d that gives lift + d * (1 - lift / 15.4), where white at
// alpha w gave w + d * (1 - w).

// vibrant.frag's ratio of added light to alpha (MacWhiteLabel's subdued
// MultiEffect turns a fill of alpha a into grey 15.4 a at alpha a).
export const LIGHT_PER_ALPHA = 15.4;

// The plate brightness the matches are made at; the active dot's glow
// strength is matched at the same backdrop.
export const REFERENCE_BACKDROP = 0.3;

// The lift that shows as white at alpha `white` does over `backdrop`: same
// brightness there, lighter over brighter backdrops, darker over darker ones.
export function vibrantLift(white, backdrop = REFERENCE_BACKDROP) {
  const w = Math.min(1, Math.max(0, Number(white) || 0));
  const d = Math.min(1, Math.max(0, Number(backdrop) || 0));
  return w * (1 - d) / (1 - d / LIGHT_PER_ALPHA);
}
