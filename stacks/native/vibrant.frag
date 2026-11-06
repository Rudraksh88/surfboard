#version 440

// A rounded rectangle in MacWhiteLabel's subdued vibrancy. That label's
// MultiEffect (contrast 8.8, brightness 10, saturation 0 over premultiplied
// white) turns a fill of alpha a into grey 15.4 a at alpha a: light added to
// the backdrop rather than paint over it. Output the same premultiplied pair
// directly, so a solid fill needs no layer: `lift` is the added light and the
// alpha follows from the ratio.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 rectSize;
    float padding;
    float cornerRadius;
    float lift;
    float darkness;
    float darkAlpha;
};

float roundedDistance(vec2 p, vec2 halfSize, float radius) {
    vec2 q = abs(p) - halfSize + radius;
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// Straight-edge pixel coverage, as in thumbnail.frag.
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

void main() {
    vec2 full = rectSize + 2.0 * padding;
    vec2 p = qt_TexCoord0 * full - full * 0.5;
    float c = coverage(roundedDistance(p, rectSize * 0.5, cornerRadius));
    // Over a light backdrop the dock's dots turn plus-darker instead: black
    // at darkAlpha, which the caller sets to amount / backdrop so it takes
    // `amount` of light away there (a subtraction the compositor's
    // source-over cannot do directly). darkness crossfades the two.
    vec4 light = vec4(vec3(lift), lift / 15.4);
    vec4 dark = vec4(0.0, 0.0, 0.0, darkAlpha);
    fragColor = mix(light, dark, darkness) * c * qt_Opacity;
}
