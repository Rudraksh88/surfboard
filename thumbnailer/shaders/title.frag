#version 440
// A tile's title (popup.qml): MultiEffect's contrast and brightness, which
// lift the white text's light past its alpha (vibrancy over the glass), and
// a feathered pill erased from it under the window buttons while they show.
// The buttons overlay the title rather than reserving room in it. Sizes are
// the title's logical px.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    vec4 pill; // x, y, width, height
    float feather;
    float erase;
    float contrast;
    float brightness;
};

layout(binding = 1) uniform sampler2D source;

void main()
{
    vec4 color = texture(source, qt_TexCoord0);
    // MultiEffect's colour steps, in its order, on premultiplied colour (its
    // saturation leaves the white text as it is).
    color.rgb = (color.rgb - 0.5 * color.a) * (1.0 + contrast) + 0.5 * color.a;
    color.rgb += brightness * color.a;

    vec2 halfSize = 0.5 * pill.zw;
    float r = min(halfSize.x, halfSize.y);
    vec2 q = abs(qt_TexCoord0 * size - pill.xy - halfSize) - halfSize + vec2(r);
    float d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
    float inside = 1.0 - smoothstep(0.0, feather, d);
    fragColor = color * (1.0 - erase * inside) * qt_Opacity;
}
