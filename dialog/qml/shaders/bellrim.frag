#version 440

// The Grid panel's bell light on the dialog card, after Rex's glass: the top
// and bottom light swells to the middle of the edge in a cosine bell (0.70 at
// the ends), a rim runs down the sides fading out at mid-height, and a glow
// under the rim falls off exponentially. It evaluates per fragment what
// paintBellLight (stacks/native/tooltippaint.cpp) paints into the Grid, with
// glassblob.frag's helpers for the header pill. macdialog
// (~/dev/macdialog qml/shaders/bellrim.frag) carries this file; keep the two
// in step:
//  - the light's contour bands, each a stroke of width step + 0.5 at insets
//    innerEdge + i step, added rather than composited over each other: the
//    rim over each device pixel's footprint, the glow on 1x rows read
//    bilinearly;
//  - the top/bottom fades over the card's height, the bell across its width
//    and the side rim, |2t - 1| down the height;
//  - the light kept inside the outline's inner edge, and the sum dithered, so
//    a faint glow has no contour bands.
// The painter's contours keep the corner radius and move the corner inwards
// (its path at inset i is the card's outline for a box shrunk by i), so the
// depth of a point is solved on the card's own cubic corner rather than taken
// from a distance function.
//
// The light goes out with zero alpha, which turns Qt Quick's premultiplied
// src-over into plus-lighter (as additive.frag does for the 1 px rim it
// replaces); `additive` 0 draws it as white src-over instead.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 itemSize;
    float cornerRadius;
    float handleFactor; // the cubic corner's handle, as a fraction of the radius
    float innerEdge;    // the outline's inner edge: the light starts here
    float rimDepth;
    float rimLight;
    float glowDepth;
    float glowLight;
    float additive;
};

const float kBellEnds = 0.70;
const float kSideRim = 0.35;
const float kGlowFalloff = 2.5;

// The top-left corner about its centre, radius 1: from the side's end (-1, 0)
// to the top's (0, -1), handles along both edges.
vec2 corner(float t) {
    float u = 1.0 - t;
    float b = 3.0 * u * u * t;
    float c = 3.0 * u * t * t;
    return vec2(-(u * u * u) - b - c * handleFactor, -b * handleFactor - c - t * t * t);
}

// How far in the contour through p lies. q is p measured from the nearest
// side and the nearest of top and bottom. The contour at inset i has its
// corner centre at (i + r, i + r), so a corner point is that centre plus
// r corner(t): q.x - q.y fixes t (corner.x - corner.y rises from -1 to 1),
// and i follows. Beyond the corner the contour is a straight edge.
float depthAt(vec2 p) {
    vec2 q = min(p, itemSize - p);
    float r = clamp(cornerRadius, 0.0, 0.5 * min(itemSize.x, itemSize.y));
    float diff = q.x - q.y;
    if (r <= 0.0 || abs(diff) >= r) return min(q.x, q.y);
    float target = diff / r;
    float lo = 0.0;
    float hi = 1.0;
    for (int i = 0; i < 18; ++i) {
        float mid = 0.5 * (lo + hi);
        vec2 b = corner(mid);
        if (b.x - b.y < target) lo = mid; else hi = mid;
    }
    return q.x - r - r * corner(0.5 * (lo + hi)).x;
}

// Straight-edge pixel coverage of distance < 0, as in glassblob.frag.
float coverage(float distance) {
    vec2 slope = abs(vec2(dFdx(distance), dFdy(distance)));
    float major = max(max(slope.x, slope.y), 0.00001);
    float minor = min(slope.x, slope.y);
    float x = abs(distance);
    float tail;
    if (x >= 0.5 * (major + minor)) {
        tail = 0.0;
    } else if (x <= 0.5 * (major - minor)) {
        tail = 0.5 - x / major;
    } else {
        float edge = 0.5 * (major + minor) - x;
        tail = edge * edge / (2.0 * major * max(minor, 0.00001));
    }
    return distance < 0.0 ? 1.0 - tail : tail;
}

float bell(float t) {
    return (1.0 + kBellEnds) * 0.5 + (1.0 - kBellEnds) * 0.5 * cos(6.28318530718 * (clamp(t, 0.0, 1.0) - 0.5));
}

float glowFalloff(float u) {
    float end = exp(-kGlowFalloff);
    return (exp(-kGlowFalloff * u) - end) / (1.0 - end);
}

// The bands' added light over depths lo .. hi, per unit of depth: each band a
// stroke of width step + 0.5 on its contour, at its shape's value.
float bandsAdded(float lo, float hi, float depth, bool exponential) {
    if (depth <= 0.0) return 0.0;
    float steps = max(ceil(depth), 1.0);
    float step = depth / steps;
    float halfWidth = (step + 0.5) * 0.5;
    float sum = 0.0;
    for (int i = 0; i < 64; ++i) {
        if (float(i) >= steps) break;
        float centre = innerEdge + float(i) * step;
        float u = float(i) / steps;
        float shape = exponential ? glowFalloff(u) : 1.0 - u;
        sum += shape * clamp(min(hi, centre + halfWidth) - max(lo, centre - halfWidth), 0.0, hi - lo);
    }
    return sum / (hi - lo);
}

// The glow at `depth`: its 1x rows, bilinearly.
float bellGlow(float depth) {
    if (glowLight <= 0.0) return 0.0;
    float f = depth - 0.5;
    float row = floor(f);
    float a = row < 0.0 ? 0.0 : bandsAdded(row, row + 1.0, glowDepth, true);
    float b = row + 1.0 < 0.0 ? 0.0 : bandsAdded(row + 1.0, row + 2.0, glowDepth, true);
    return glowLight * mix(a, b, f - row);
}

// The rim over this device pixel's footprint (`unit` logical px deep).
float bellRimLight(float depth, float unit) {
    if (rimLight <= 0.0) return 0.0;
    return rimLight * bandsAdded(depth - 0.5 * unit, depth + 0.5 * unit, rimDepth, false);
}

// The painter's vertical mask: 1 at the top, 0 from `fade` to 1 - fade of the
// height, 1 again at the bottom.
float verticalMask(float y, float height, float bandDepth) {
    float fade = clamp((innerEdge + cornerRadius * 0.5 + bandDepth) / height, 0.0, 0.5);
    if (fade <= 0.0) return 0.0;
    float t = y / height;
    return clamp(max(1.0 - t / fade, (t - (1.0 - fade)) / fade), 0.0, 1.0);
}

// Triangular dither in (-1, 1) code values, fixed per screen pixel. Floats
// only (Dave Hoskins' hash12): the shader also bakes for GLSL without uints.
float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

float dither(vec2 pixel) {
    return hash12(pixel) + hash12(pixel + vec2(17.0, 59.0)) - 1.0;
}

void main() {
    vec2 p = qt_TexCoord0 * itemSize;
    float depth = depthAt(p);
    // Derivatives first, while every fragment of the quad is still running.
    float inside = coverage(innerEdge - depth);
    float unit = length(vec2(dFdx(p.x), dFdy(p.x)));
    float height = max(itemSize.y, 1.0);
    float lit = 0.0;
    if (inside > 0.0 && depth < innerEdge + max(rimDepth, glowDepth) + 2.0) {
        float t = clamp(p.y / height, 0.0, 1.0);
        float rimRow = max(verticalMask(p.y, height, rimDepth), kSideRim * abs(2.0 * t - 1.0));
        lit = (bellGlow(depth) * verticalMask(p.y, height, glowDepth) + bellRimLight(depth, unit) * rimRow)
            * bell(p.x / max(itemSize.x, 1.0)) * inside * qt_Opacity;
    }
    float v = 0.0;
    if (lit > 0.0)
        v = max(floor(lit * 255.0 + dither(gl_FragCoord.xy) + 0.5), 0.0) / 255.0;
    fragColor = vec4(v, v, v, additive > 0.5 ? 0.0 : v);
}
