#version 440

// Tooltip glass (or its Dual style) on up to two capsules, for the Grid
// header's action pill and its split into a folder button and a search field.
// The capsules combine as a plain union with a liquid bridge between their
// facing caps: the region bounded above and below by arcs of a fillet circle
// tangent to both caps (SplitMotion.js sizes it), so its junctions are concave
// and tangent, its waist is round and it never rises above the capsules. As it
// thins it melts into a field blend of the capsules (a quadratic smooth union,
// as metaballs merge), which also shapes the parted caps' receding swellings.
// It evaluates what the tooltip painter (tooltippaint.cpp, Glass style) draws,
// per fragment, so the capsules match a TooltipSurface pill:
//  - the fill on the outline at `inset`;
//  - each light band as the painter builds it: `steps` strokes of width
//    step + 0.5 on the contours at insets innerEdge + i step, alpha fading
//    inwards, composited over each other on a 1x light map, masked by the
//    vertical top/bottom fade, then scaled up bilinearly and added to the fill
//    colour without alpha (plus-lighter);
//  - the plus-darker outer ring: black over, stroked on the outline, with the
//    horizontal side-to-centre gradient.
// The painter's contours at inset i are the capsule shrunk by i, which are
// exactly the level sets of the capsule's distance function; the cubic corner
// handle k becomes a p-norm exponent with the same 45-degree extent.
// SplitMotion.js mirrors the outline (capsuleDistance, outlineDistance) for
// the motion and its tests, and GlassBlobTest.qml checks the two draw the
// same: change them together.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 itemSize;
    vec4 first;         // capsule rectangles in item coordinates (x, y, w, h)
    vec4 second;        // zero width: absent
    vec4 bridge;        // on y = neckY: facing cap centres x1, x2, and the upper
                        // fillet circle's centre x and height above the line
    float bridgeRadius; // the fillet circle's radius; zero: no bridge
    float melt;         // 0 .. 1: the outline fades into the field blend
    float meltRadius;   // the field blend's smooth-union radius
    float neckY;
    float cornerExponent;
    float inset;
    float innerEdge;
    float bodyRadius;   // the requested radius, as the painter's fade uses it
    vec4 fillColor;     // premultiplied
    float deepDepth;
    float deepLight;
    float rimDepth;
    float rimLight;
    float outerWidth;
    float outerOpacity;
    float outerCenterStrength;
    float outerCornerReach;
    float dual;         // 1: the painter's Dual style instead of glass
    vec4 outerColor;    // Dual rings, premultiplied (inner at 20% alpha)
    vec4 innerColor;
    float coverageOnly; // 1: the fill's coverage alone, as a mask
    float bellRim;      // 1: the Grid panel's bell light (tooltippaint.cpp paintBellLight)
    // bellRim's shape (tooltippaint.h Paint): the bell's share at a capsule's
    // ends, the side rim's next to the corners and at mid-height with the
    // curve between them, the glow's falloff, and the light (premultiplied).
    float bellEnds;
    float sideRim;
    float sideRimMiddle;
    float sideRimCurve;
    float bellFalloff;
    vec4 lightColor;
    // The caps' continuous curve (capsuleDistance): their reach along the long
    // side in radii and the exponent where they meet it; 1 and cornerExponent:
    // plain p-norm corners.
    float capReach;
    float capJunctionExponent;
    // Merged (SplitMotion's pillMerge, 0 .. 1): the pair drawn as one pill
    // from the first capsule's end to the second's, the first showing only
    // where it stands out more than firstSlack px past that pill (its squash);
    // 0: two capsules.
    float pillMerge;
    float firstSlack;
    // How far the facing ends (the first capsule's right, the second's left)
    // are circles, which the bridge is tangent to (SplitMotion's
    // facingCircle).
    float facingCircle;
    // The first capsule's share of the per-capsule terms (SplitMotion's
    // folderShare); 1: as its distance gives.
    float firstShare;
    // The outer ring fades from its full opacity at a cap's middle to its
    // centre strength this far (radians) up the cap, by angle about the cap's
    // centre, as macOS 26's nav pills do; 0: the painter's horizontal
    // gradient.
    float ringFadeAngle;
    // A touch glow (TouchGlow.js): light added in a Gaussian of radius
    // (sigma) glowRadius about glowCenter, glowStrength of glowColor
    // (premultiplied) at its centre; on the whole glass, or only on the first
    // (glowCapsule 1) or second (2) capsule. Strength 0: none.
    vec2 glowCenter;
    float glowRadius;
    float glowStrength;
    vec4 glowColor;
    float glowCapsule;
    // A second glow of the same colour, the hover's (fainter): its own
    // centre, radius, strength and capsule. Where both light the glass the
    // brighter shows (max, not sum).
    vec2 hoverCenter;
    float hoverRadius;
    float hoverStrength;
    float hoverCapsule;
    // bellRim's bell over each capsule's straight span only (the glass-light
    // skill, after MusiK's card, be2fe76): bellEnds where the caps begin (the
    // continuous caps' reach), bellPeak mid-span, on the glow and the top and
    // bottom rim, the side rim at sideBell. 0: the painter's bell across the
    // whole capsule, on all of the light (the Grid pill's). The skill's two
    // other changes are not needed here: these contours are the outline's
    // true offsets (capsuleDistance), so they pack evenly round the caps, and
    // the light takes no tint (Settings' field sits on a flat fill).
    float bellSpan;
    float bellPeak;
    float sideBell;
    // How the touch and hover glows join: 0, the brighter (max); above 0, the
    // p-norm (touch^p + hover^p)^(1/p) with p = glowBlend, so where a
    // spreading ripple crosses a held hover glow the light bends instead of
    // kinking (a kink read as a dark band travelling out with the ripple),
    // while either glow alone, and no glow, stay exactly as they are. (A
    // polynomial smooth max first, 178, added a quarter of its width where
    // the two were equal, nothing included: the whole pill lit while
    // hovered and dropped in one frame as the hover's fade ended: user.)
    float glowBlend;
};

// A capsule's signed distance. Its caps are p-norm corners of the radius with
// exponent cornerExponent; with capReach > 1 (the Grid header's pill, after
// Apple's continuous capsules) a corner reaches capReach radii along the long
// side and its exponent eases from cornerExponent at the end to
// capJunctionExponent where it meets that side, so the curvature fades out
// there instead of stopping at a tangent point. Such a corner's distance is
// its level set's (f - 1) / |grad f|: exact on the outline, close nearby.
// The end on `facing`'s side (1 right, -1 left, 0 none) is facingCircle of
// the way to a circle. SplitMotion.js mirrors this.
float capsuleDistance(vec2 p, vec4 rect, float facing) {
    vec2 halfSize = rect.zw * 0.5;
    float radius = min(halfSize.x, halfSize.y);
    float exponent = cornerExponent, reach = capReach, junctionEnd = capJunctionExponent;
    if (facing != 0.0 && facingCircle > 0.0 && (p.x - rect.x - halfSize.x) * facing > 0.0) {
        exponent = mix(exponent, 2.0, facingCircle);
        junctionEnd = mix(junctionEnd, 2.0, facingCircle);
        reach = mix(reach, 1.0, facingCircle);
    }
    vec2 c = abs(p - rect.xy - halfSize);
    if (reach <= 1.0 && junctionEnd == exponent) {
        vec2 q = c - halfSize + radius;
        vec2 outside = max(q, vec2(0.0));
        float corner = pow(pow(outside.x, exponent) + pow(outside.y, exponent), 1.0 / exponent);
        return corner + min(max(q.x, q.y), 0.0) - radius;
    }
    // The long side along x.
    bool wide = halfSize.x >= halfSize.y;
    vec2 h = wide ? halfSize : halfSize.yx;
    vec2 a = wide ? c : c.yx;
    vec2 box = vec2(min(radius * reach, h.x), radius);
    // A capsule too short for the reach eases back to plain corners (a round
    // button stays round).
    float stretch = reach > 1.0 ? clamp((box.x / radius - 1.0) / (reach - 1.0), 0.0, 1.0) : 0.0;
    vec2 q = a - h + box;
    if (q.x <= 0.0 && q.y <= 0.0) return max(q.x - box.x, q.y - box.y);
    vec2 u = max(q, vec2(0.0)) / box;
    float t = atan(u.y, u.x) * 0.636619772;   // 0 at the end, 1 at the long side
    float junction = mix(exponent, junctionEnd, stretch);
    float n = mix(exponent, junction, t * t * (3.0 - 2.0 * t));
    float f = pow(pow(u.x, n) + pow(u.y, n), 1.0 / n);
    vec2 g = pow(f, 1.0 - n) * pow(u, vec2(n - 1.0)) / box;
    return (f - 1.0) / max(length(g), 1e-6);
}

// Straight-edge pixel coverage of distance < 0, as in thumbnail.frag.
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

// One 1x light-map row, `row` pixels in from the edge: the band's strokes
// composited over each other, weighted by how much of the row each covers.
float bandRow(float row, float depth, float amount) {
    if (row < 0.0 || depth <= 0.0 || amount <= 0.0) return 0.0;
    float steps = max(ceil(depth), 1.0);
    float step = depth / steps;
    float halfWidth = (step + 0.5) * 0.5;
    float alpha = 0.0;
    for (int i = 0; i < 64; ++i) {
        if (float(i) >= steps) break;
        float centre = max(innerEdge + float(i) * step, inset);
        float cover = clamp(min(row + 1.0, centre + halfWidth) - max(row, centre - halfWidth), 0.0, 1.0);
        float a = amount * (1.0 - float(i) / steps) * cover;
        alpha = a + alpha * (1.0 - a);
    }
    return alpha;
}

// The light map sampled bilinearly `depth` logical pixels in from the edge.
float light(float depth, float bandDepth, float amount) {
    float f = depth - 0.5;
    float row = floor(f);
    return mix(bandRow(row, bandDepth, amount), bandRow(row + 1.0, bandDepth, amount), f - row);
}

// bellRim: the light as paintBellLight builds it (tooltippaint.cpp), after
// Rex's glass. Top and bottom light swelling to mid-capsule in a cosine bell
// (bellEnds at the ends), a rim down the sides from sideRim next to the
// corners to sideRimMiddle at mid-height, a glow falling off exponentially;
// contour bands added rather than composited (the glow at the helper's 1x
// rows, read bilinearly; the rim per device pixel), and the sum dithered, so
// a faint glow has no contour bands.
float bell(float t) {
    return (1.0 + bellEnds) * 0.5 + (1.0 - bellEnds) * 0.5 * cos(6.28318530718 * (clamp(t, 0.0, 1.0) - 0.5));
}

// The bell at x on one capsule: across all of it, or (bellSpan) over its
// straight span, from bellEnds where a cap's curve begins to bellPeak.
float bellAcross(float x, vec4 rect) {
    if (bellSpan < 0.5) return bell((x - rect.x) / max(rect.z, 1.0));
    float cap = min(0.5 * min(rect.z, rect.w) * max(capReach, 1.0), 0.5 * rect.z);
    float t = clamp((x - rect.x - cap) / max(rect.z - 2.0 * cap, 1.0), 0.0, 1.0);
    return (bellPeak + bellEnds) * 0.5 + (bellPeak - bellEnds) * 0.5 * cos(6.28318530718 * (t - 0.5));
}

// exp(-k u), rescaled to run from 1 to 0; linear when k is (almost) zero.
float glowFalloff(float u) {
    if (bellFalloff < 1e-4) return 1.0 - u;
    float end = exp(-bellFalloff);
    return (exp(-bellFalloff * u) - end) / (1.0 - end);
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
        float centre = max(innerEdge + float(i) * step, inset);
        float u = float(i) / steps;
        float shape = exponential ? glowFalloff(u) : 1.0 - u;
        sum += shape * clamp(min(hi, centre + halfWidth) - max(lo, centre - halfWidth), 0.0, hi - lo);
    }
    return sum / (hi - lo);
}

// The glow at `depth`: its 1x rows, bilinearly.
float bellGlow(float depth) {
    if (deepLight <= 0.0) return 0.0;
    float f = depth - 0.5;
    float row = floor(f);
    float a = row < 0.0 ? 0.0 : bandsAdded(row, row + 1.0, deepDepth, true);
    float b = row + 1.0 < 0.0 ? 0.0 : bandsAdded(row + 1.0, row + 2.0, deepDepth, true);
    return deepLight * mix(a, b, f - row);
}

// The rim over this device pixel's footprint (`unit` logical px deep).
float bellRimLight(float depth, float unit) {
    if (rimLight <= 0.0) return 0.0;
    return rimLight * bandsAdded(depth - 0.5 * unit, depth + 0.5 * unit, rimDepth, false);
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

// The painter's vertical mask: 1 at the top, 0 from `fade` to 1 - fade of the
// body height, 1 again at the bottom.
float verticalMask(float y, float bodyBottom, float bandDepth) {
    float fade = clamp((innerEdge + bodyRadius * 0.5 + bandDepth) / max(bodyBottom, 1.0), 0.0, 0.5);
    float t = y / max(bodyBottom, 1.0);
    if (fade <= 0.0) return 0.0;
    return clamp(max(1.0 - t / fade, (t - (1.0 - fade)) / fade), 0.0, 1.0);
}

// The outer ring's opacity at p on one capsule.
float ringOpacity(vec2 p, vec4 rect) {
    float centre = outerOpacity * outerCenterStrength;
    if (ringFadeAngle > 0.0) {
        float r = 0.5 * min(rect.z, rect.w);
        float left = rect.x + r, right = rect.x + rect.z - r;
        float beyond = max(max(left - p.x, p.x - right), 0.0);
        float angle = atan(abs(p.y - rect.y - 0.5 * rect.w), beyond);
        return mix(outerOpacity, centre, clamp(angle / ringFadeAngle, 0.0, 1.0));
    }
    float x = p.x;
    float t = clamp((x - rect.x) / max(rect.z, 1.0), 0.0, 1.0);
    float side = clamp((bodyRadius * outerCornerReach + outerWidth) / max(rect.z, 1.0), 0.05, 0.25);
    float edge = min(t, 1.0 - t);
    return mix(outerOpacity, centre, clamp(edge / side, 0.0, 1.0));
}

// Area of the pixel between depths a and b (a < b): a stroke centred on a
// contour. Differencing two edge coverages stays exact for thin rings, where
// a distance with a kink at the centre (abs) breaks the slope estimate.
float band(float d, float a, float b) {
    return max(coverage(d + a) - coverage(d + b), 0.0);
}

float cross2(vec2 a, vec2 b) {
    return a.x * b.y - a.y * b.x;
}

// The bridge: inside the wedge from the upper fillet circle's centre to both
// cap centres, whatever lies outside that circle (mirrored below the centre
// line). Its edge meets each cap at the tangent point, where the two
// distances agree.
float bridgeDistance(vec2 p) {
    if (bridgeRadius <= 0.0) return 1e5;
    vec2 q = vec2(p.x, abs(p.y - neckY));
    vec2 centre = bridge.zw;
    vec2 v = q - centre;
    if (cross2(vec2(bridge.x, 0.0) - centre, v) < 0.0 || cross2(v, vec2(bridge.y, 0.0) - centre) < 0.0)
        return 1e5;
    return bridgeRadius - length(v);
}

// The touch glow added to `rgb` (premultiplied) at p, inside the glass
// (`fill`), on the capsule glowCapsule picks (distances a and b). Added as
// the bell light is, dithered (the gradient spans few codes), where it adds
// half a code or more: beyond, dithering a nothing would scatter single codes
// over the glass. glowStrength is uniform, so derivatives stay defined.
float glowAt(vec2 p, vec2 centre, float radius, float strength, float capsule, float a, float b) {
    if (strength <= 0.0) return 0.0;
    vec2 off = p - centre;
    float r = max(radius, 0.5);
    float mask = capsule < 0.5 ? 1.0 : coverage((capsule < 1.5 ? a : b) + inset);
    return strength * exp(-0.5 * dot(off, off) / (r * r)) * mask;
}

vec3 touchGlow(vec3 rgb, vec2 p, float a, float b, float fill) {
    if (glowStrength <= 0.0 && hoverStrength <= 0.0) return rgb;
    float touch = glowAt(p, glowCenter, glowRadius, glowStrength, glowCapsule, a, b);
    float hover = glowAt(p, hoverCenter, hoverRadius, hoverStrength, hoverCapsule, a, b);
    float lit = max(touch, hover);
    if (glowBlend > 0.0 && lit > 0.0)
        lit = pow(pow(touch, glowBlend) + pow(hover, glowBlend), 1.0 / glowBlend);
    lit *= fill;
    if (lit * 255.0 * max(glowColor.r, max(glowColor.g, glowColor.b)) < 0.5) return rgb;
    vec3 code = floor(lit * 255.0 * glowColor.rgb + dither(gl_FragCoord.xy + vec2(31.0, 7.0)) + 0.5);
    return min(rgb + max(code, vec3(0.0)) / 255.0, vec3(1.0));
}

// Quadratic polynomial smooth minimum: a blend of radius k.
float smoothUnion(float a, float b, float k) {
    float h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

void main() {
    vec2 p = qt_TexCoord0 * itemSize;
    float a = capsuleDistance(p, first, 1.0);
    float b = second.z > 0.0 ? capsuleDistance(p, second, -1.0) : 1e5;
    float plain = min(a, b);
    float d = min(plain, bridgeDistance(p));
    if (melt > 0.0) {
        float field = meltRadius > 0.0 ? smoothUnion(a, b, meltRadius) : plain;
        // A smooth union lifts where two edges run close, as the shoulders do
        // around the break: the pill's own top and bottom lines bound it.
        field = max(field, abs(p.y - neckY) - 0.5 * max(first.w, second.w));
        d = mix(d, field, melt);
        // The blend compresses its distances where the capsules pull against
        // each other (their facing sides), which would widen the ring and the
        // light bands there: rescale to true distances (the outline, where
        // d is zero, stays put). Only within the blend's reach: elsewhere the
        // capsules' own distances are kept, so continuous caps (whose
        // distance is exact only on the outline) do not shift their bands the
        // frame the melt starts.
        float unit = length(vec2(dFdx(p.x), dFdy(p.x)));
        float reachShare = meltRadius > 0.0 ? clamp(1.0 - abs(a - b) / meltRadius, 0.0, 1.0) : 0.0;
        float rescale = clamp(length(vec2(dFdx(d), dFdy(d))) / max(unit, 1e-6), 0.25, 1.0);
        d /= mix(1.0, rescale, reachShare);
    }
    // Merged, one pill: the bridge is flat by then, and drawn as two capsules
    // the folder's round end would turn into the pill's continuous cap only
    // once home. The shapes are morphed by their distances.
    vec4 firstRect = first;
    if (pillMerge > 0.0 && second.z > 0.0) {
        float left = min(first.x, second.x);
        vec4 pill = vec4(left, second.y, second.x + second.z - left, second.w);
        float joined = capsuleDistance(p, pill, 0.0);
        float squash = max(a, joined - firstSlack);
        float merged = min(min(joined, b), squash);
        d = mix(d, merged, pillMerge);
        plain = mix(plain, merged, pillMerge);
        a = mix(a, min(joined, squash), pillMerge);
        firstRect = mix(first, pill, pillMerge);
    }
    if (coverageOnly > 0.5) {
        fragColor = vec4(coverage(d + inset)) * qt_Opacity;
        return;
    }
    // Share of the first capsule for per-capsule terms, eased across the bridge.
    float weight = clamp(0.5 + 0.5 * (b - a) / clamp(max(bridgeRadius, meltRadius), 0.75, 12.0), 0.0, 1.0) * firstShare;
    vec4 rect = mix(second, firstRect, weight);
    // Between the caps, where the bridge or the blend adds to the capsules, the
    // dark ring fades where a neck is thin (|y| - d estimates its half-height),
    // so one about to part (or just joined) reads as glass rather than a black
    // thread, and the rings meeting in its X do not knot. Parted, only along
    // the edge: across a tip (the edge facing sideways) the ring stays, or the
    // tip would seem to poke out past its outline.
    vec2 slope = vec2(dFdx(d), dFdy(d));
    float along = bridgeRadius > 0.0 ? 1.0 : slope.y * slope.y / max(dot(slope, slope), 1e-8);
    float thin = p.x > bridge.x && p.x < bridge.y && d < plain - 0.01
        ? mix(1.0, smoothstep(0.75, 4.0, abs(p.y - neckY) - d), along) : 1.0;
    float depth = -d;
    float bodyBottom = rect.w - inset;
    float y = p.y - rect.y;

    float fill = coverage(d + inset);
    vec4 colour = fillColor * fill;
    if (dual > 0.5) {
        colour.rgb = touchGlow(colour.rgb, p, a, b, fill);
        // Dual: an opaque 1 px ring on the outline, a 20% white one inside it.
        float outer = band(d, inset - 0.5, inset + 0.5) * thin;
        colour = colour * (1.0 - outer) + outerColor * outer;
        float inner = band(d, inset + 0.5, inset + 1.5) * thin;
        colour = colour * (1.0 - innerColor.a * inner) + innerColor * inner;
        fragColor = colour * qt_Opacity;
        return;
    }
    if (bellRim > 0.5) {
        float unit = length(vec2(dFdx(p.x), dFdy(p.x)));
        float t = clamp(y / max(bodyBottom, 1.0), 0.0, 1.0);
        float side = sideRimMiddle + (sideRim - sideRimMiddle) * pow(abs(2.0 * t - 1.0), sideRimCurve);
        // Each capsule's own bell, shared by the weight across the bridge.
        float across = mix(bellAcross(p.x, second), bellAcross(p.x, firstRect), weight);
        float lit;
        if (bellSpan > 0.5) {
            // The bell on the top and bottom light; the side rim keeps its own.
            float rimRow = max(verticalMask(y, bodyBottom, rimDepth) * across, side * sideBell);
            lit = (bellGlow(depth) * verticalMask(y, bodyBottom, deepDepth) * across
                   + bellRimLight(depth, unit) * rimRow) * coverage(d + innerEdge);
        } else {
            float rimRow = max(verticalMask(y, bodyBottom, rimDepth), side);
            lit = (bellGlow(depth) * verticalMask(y, bodyBottom, deepDepth)
                   + bellRimLight(depth, unit) * rimRow) * across * coverage(d + innerEdge);
        }
        if (lit > 0.0) {
            // White light adds one code to all three channels.
            vec3 code = floor(lit * 255.0 * lightColor.rgb + dither(gl_FragCoord.xy) + 0.5);
            colour.rgb = min(colour.rgb + max(code, vec3(0.0)) / 255.0, vec3(1.0));
        }
    } else {
        float added = light(depth, deepDepth, deepLight) * verticalMask(y, bodyBottom, deepDepth)
            + light(depth, rimDepth, rimLight) * verticalMask(y, bodyBottom, rimDepth);
        colour.rgb = min(colour.rgb + added * coverage(d + innerEdge), vec3(1.0));
    }
    colour.rgb = touchGlow(colour.rgb, p, a, b, fill);

    float ringInset = max(outerWidth, inset);
    // The ring's side-to-centre gradient: each capsule's own, shared by the
    // weight (so exact on either capsule), easing to the centre strength
    // towards the middle of a bridge, as along the middle of one outline. (An
    // interpolated rectangle jumped from one capsule's side to the middle of a
    // wider one within a pixel.)
    float capsuleShare = mix(ringOpacity(p, second), ringOpacity(p, firstRect), weight);
    float midway = 1.0 - abs(clamp((b - a) / 12.0, -1.0, 1.0));
    float onBridge = smoothstep(0.0, 2.0, plain - d);
    float ringAlpha = mix(capsuleShare, outerOpacity * outerCenterStrength, midway * onBridge);
    float ring = band(d, ringInset - outerWidth * 0.5, ringInset + outerWidth * 0.5) * ringAlpha * thin;
    colour = colour * (1.0 - ring) + vec4(0.0, 0.0, 0.0, ring);
    fragColor = colour * qt_Opacity;
}
