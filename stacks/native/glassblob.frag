#version 440

// Tooltip glass (or its Dual style) on up to two capsules, for the Grid
// header's action pill and its split into a folder button and a search field.
// The capsules combine as a plain union; a liquid neck between them, two
// tapered halves (cones with round ends), is smooth-unioned into each
// (neckLeft into the first, neckRight into the second), so their coinciding
// top and bottom edges never bulge.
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
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 itemSize;
    vec4 first;         // capsule rectangles in item coordinates (x, y, w, h)
    vec4 second;        // zero width: absent
    vec4 neckLeft;      // neck halves on y = neckY: base x, tip x, base radius,
    vec4 neckRight;     // tip radius; zero radii: absent
    float neckY;
    float blend;        // the neck's smooth-union radius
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
};

float capsuleDistance(vec2 p, vec4 rect) {
    vec2 halfSize = rect.zw * 0.5;
    float radius = min(halfSize.x, halfSize.y);
    vec2 q = abs(p - rect.xy - halfSize) - halfSize + radius;
    vec2 outside = max(q, vec2(0.0));
    float corner = pow(pow(outside.x, cornerExponent) + pow(outside.y, cornerExponent), 1.0 / cornerExponent);
    return corner + min(max(q.x, q.y), 0.0) - radius;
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

// The painter's vertical mask: 1 at the top, 0 from `fade` to 1 - fade of the
// body height, 1 again at the bottom.
float verticalMask(float y, float bodyBottom, float bandDepth) {
    float fade = clamp((innerEdge + bodyRadius * 0.5 + bandDepth) / max(bodyBottom, 1.0), 0.0, 0.5);
    float t = y / max(bodyBottom, 1.0);
    if (fade <= 0.0) return 0.0;
    return clamp(max(1.0 - t / fade, (t - (1.0 - fade)) / fade), 0.0, 1.0);
}

// The outer ring's opacity across one capsule's width.
float ringOpacity(float x, vec4 rect) {
    float t = clamp((x - rect.x) / max(rect.z, 1.0), 0.0, 1.0);
    float side = clamp((bodyRadius * outerCornerReach + outerWidth) / max(rect.z, 1.0), 0.05, 0.25);
    float centre = outerOpacity * outerCenterStrength;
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

// Exact distance to the hull of two circles (Inigo Quilez's uneven capsule):
// radius ra at pa, rb at pb. One circle inside the other is that circle.
float unevenCapsule(vec2 p, vec2 pa, vec2 pb, float ra, float rb) {
    p -= pa;
    pb -= pa;
    float h = dot(pb, pb);
    float b = ra - rb;
    if (h <= b * b + 1e-4) return ra >= rb ? length(p) - ra : length(p - pb) - rb;
    vec2 q = vec2(dot(p, vec2(pb.y, -pb.x)), dot(p, pb)) / h;
    q.x = abs(q.x);
    vec2 c = vec2(sqrt(h - b * b), b);
    float k = cross2(c, q);
    float m = dot(c, q);
    float n = dot(q, q);
    if (k < 0.0) return sqrt(h * n) - ra;
    if (k > c.x) return sqrt(h * (n + 1.0 - 2.0 * q.y)) - rb;
    return m - ra;
}

float neckHalf(vec2 p, vec4 h) {
    return unevenCapsule(p, vec2(h.x, neckY), vec2(h.y, neckY), h.z, h.w);
}

// Polynomial smooth minimum: a fillet of radius k where a and b meet.
float smoothUnion(float a, float b, float k) {
    float h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

void main() {
    vec2 p = qt_TexCoord0 * itemSize;
    float a = capsuleDistance(p, first);
    float b = second.z > 0.0 ? capsuleDistance(p, second) : 1e5;
    // A neck with no blend joins as a plain union (while the capsules overlap
    // it spans them at full height).
    if (neckLeft.z > 0.0) {
        float n = neckHalf(p, neckLeft);
        a = blend > 0.0 ? smoothUnion(a, n, blend) : min(a, n);
    }
    if (neckRight.z > 0.0) {
        float n = neckHalf(p, neckRight);
        b = blend > 0.0 ? smoothUnion(b, n, blend) : min(b, n);
    }
    float d = min(a, b);
    // Share of the first capsule for per-capsule terms, eased across the neck.
    float weight = clamp(0.5 + 0.5 * (b - a) / max(blend, 0.75), 0.0, 1.0);
    vec4 rect = mix(second, first, weight);
    float depth = -d;
    float bodyBottom = rect.w - inset;
    float y = p.y - rect.y;

    float fill = coverage(d + inset);
    vec4 colour = fillColor * fill;
    if (dual > 0.5) {
        // Dual: an opaque 1 px ring on the outline, a 20% white one inside it.
        float outer = band(d, inset - 0.5, inset + 0.5);
        colour = colour * (1.0 - outer) + outerColor * outer;
        float inner = band(d, inset + 0.5, inset + 1.5);
        colour = colour * (1.0 - innerColor.a * inner) + innerColor * inner;
        fragColor = colour * qt_Opacity;
        return;
    }
    float added = light(depth, deepDepth, deepLight) * verticalMask(y, bodyBottom, deepDepth)
        + light(depth, rimDepth, rimLight) * verticalMask(y, bodyBottom, rimDepth);
    colour.rgb = min(colour.rgb + added * coverage(d + innerEdge), vec3(1.0));

    float ringInset = max(outerWidth, inset);
    float ring = band(d, ringInset - outerWidth * 0.5, ringInset + outerWidth * 0.5) * ringOpacity(p.x, rect);
    colour = colour * (1.0 - ring) + vec4(0.0, 0.0, 0.0, ring);
    fragColor = colour * qt_Opacity;
}
