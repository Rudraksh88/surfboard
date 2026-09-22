#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 bodySize;
    float padding;
    float cornerRadius;
    float frameWidth;
    vec4 frameColor;
};
layout(binding = 1) uniform sampler2D source;

float roundedDistance(vec2 p, vec2 halfSize, float radius) {
    vec2 q = abs(p) - halfSize + radius;
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// Integrate a locally straight edge over the final square screen pixel.
// Unlike a texture-space feather, this follows rotation and animated scale.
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
    vec2 halfSize = bodySize * 0.5;
    vec2 p = (qt_TexCoord0 - 0.5) * (bodySize + 2.0 * padding);
    float radius = clamp(cornerRadius, 0.0, min(halfSize.x, halfSize.y));
    float inset = clamp(frameWidth, 0.0, min(halfSize.x, halfSize.y));
    float outer = coverage(roundedDistance(p, halfSize, radius));
    float inner = coverage(roundedDistance(p, halfSize - inset, max(0.0, radius - inset)));
    if (min(halfSize.x, halfSize.y) <= inset) inner = 0.0;
    inner = min(inner, outer);
    // PreserveAspectFit is represented by bodySize. The inset crops the image,
    // as the old mask did; it does not squeeze the picture into the frame.
    vec2 uv = clamp(p / max(bodySize, vec2(0.00001)) + 0.5, vec2(0.0), vec2(1.0));
    vec4 photo = texture(source, uv);
    // Both inputs are premultiplied. Disjoint area weights avoid a seam or
    // double-alpha darkening where the picture meets the translucent frame.
    fragColor = (photo * inner + frameColor * (outer - inner)) * qt_Opacity;
}
