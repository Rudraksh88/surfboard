#version 440
// A window's capture inside its tile, cut to the tile's squircle: the
// popup's corner shape (superellipse exponent matched to its cubic K, as the
// pointed blur mask matches it) at the concentric radius. Antialiased over
// one device pixel; sizes are device pixels.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    float radius;
    float exponent;
};

layout(binding = 1) uniform sampler2D source;

float squircleDistance(vec2 p, vec2 halfSize, float r, float n)
{
    vec2 q = abs(p) - halfSize + vec2(r);
    vec2 o = max(q, vec2(0.0));
    return min(max(q.x, q.y), 0.0) + pow(pow(o.x, n) + pow(o.y, n), 1.0 / n) - r;
}

void main()
{
    vec2 p = (qt_TexCoord0 - 0.5) * size;
    float r = min(radius, 0.5 * min(size.x, size.y));
    float d = squircleDistance(p, 0.5 * size, r, exponent);
    float coverage = clamp(0.5 - d / max(fwidth(d), 1e-4), 0.0, 1.0);
    fragColor = texture(source, qt_TexCoord0) * coverage * qt_Opacity;
}
