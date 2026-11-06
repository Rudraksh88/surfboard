#version 440
// A tile's frame: its squircle filled with `fill`, and a ring of `ringWidth`
// just outside it in `ring` (hover / active window), so the ring never lies
// over the capture. The item extends `inset` past the frame on every side to
// hold the ring. Same corner as squircle.frag; sizes are device pixels.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    float inset;
    float radius;
    float exponent;
    float ringWidth;
    vec4 fill;
    vec4 ring;
};

float squircleDistance(vec2 p, vec2 halfSize, float r, float n)
{
    vec2 q = abs(p) - halfSize + vec2(r);
    vec2 o = max(q, vec2(0.0));
    return min(max(q.x, q.y), 0.0) + pow(pow(o.x, n) + pow(o.y, n), 1.0 / n) - r;
}

void main()
{
    vec2 p = (qt_TexCoord0 - 0.5) * size;
    vec2 halfFrame = 0.5 * size - vec2(inset);
    float r = min(radius, min(halfFrame.x, halfFrame.y));
    float d = squircleDistance(p, halfFrame, r, exponent);
    float inner = clamp(0.5 - d / max(fwidth(d), 1e-4), 0.0, 1.0);
    // The ring's outer edge is concentric: radius and half size grow together.
    float dOuter = squircleDistance(p, halfFrame + vec2(ringWidth), r + ringWidth, exponent);
    float outer = clamp(0.5 - dOuter / max(fwidth(dOuter), 1e-4), 0.0, 1.0);
    // ShaderEffect hands color properties over premultiplied already.
    fragColor = (fill * inner + ring * max(outer - inner, 0.0)) * qt_Opacity;
}
