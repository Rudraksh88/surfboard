#version 440

// A layer's content clipped to a rounded rect and faded out towards its top
// and bottom edges (Settings: the outline thumbnails' rounded corners, and
// the section column's scroll fades, CSS
// `mask-image: linear-gradient(transparent, black fadeTop, black calc(100% -
// fadeBottom), transparent)`). Sizes are logical px.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 itemSize;
    float radius;
    float fadeTop;
    float fadeBottom;
};
layout(binding = 1) uniform sampler2D source;

void main() {
    vec2 p = qt_TexCoord0 * itemSize;
    float a = 1.0;
    if (radius > 0.0) {
        vec2 q = abs(p - itemSize * 0.5) - itemSize * 0.5 + radius;
        float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
        a = clamp(0.5 - d / max(fwidth(d), 1e-4), 0.0, 1.0);
    }
    if (fadeTop > 0.0) a *= clamp(p.y / fadeTop, 0.0, 1.0);
    if (fadeBottom > 0.0) a *= clamp((itemSize.y - p.y) / fadeBottom, 0.0, 1.0);
    fragColor = texture(source, qt_TexCoord0) * a * qt_Opacity;
}
