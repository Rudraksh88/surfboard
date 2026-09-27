#version 440

// One pass of the blur behind the Grid header's glass pill
// (surfaces/HeaderBackdrop.qml), a Gaussian of constant width along
// `direction`: across the rows of the scrolled content under the pill's area,
// faded as the header strip fades it (edgeblur.frag's topDepth), then down the
// columns of that result. Blurring what the strip shows, not the raw rows,
// keeps content above the pill as faint in the blur as it is beside it.
// Nothing lies outside the source: samples there count as transparent.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec4 area;         // this pass's rectangle in the source's coordinates (logical px)
    vec2 sourceSize;   // the source's size (logical px)
    vec2 sourceTexels; // and in texels
    vec2 direction;    // (1, 0) across the rows, (0, 1) down the columns
    float sigma;       // logical px
    float topHeight;   // the header strip, as in edgeblur.frag; 0: no fade
    float topAlpha;
    float topFadeEnd;
};
layout(binding = 1) uniform sampler2D source;

float topDepth(float y, float end) {
    return topHeight > 0.0 ? smoothstep(0.0, end, 1.0 - y / topHeight) : 0.0;
}

vec4 tap(vec2 uv) {
    vec2 inside = step(vec2(0.0), uv) * step(uv, vec2(1.0));
    return texture(source, uv) * inside.x * inside.y;
}

void main() {
    vec2 p = area.xy + qt_TexCoord0 * area.zw;
    vec2 uv = p / sourceSize;
    // Two texels per bilinear fetch, as in edgeblur.frag, whatever resolution
    // the source has.
    vec2 stride = direction / sourceTexels;
    float s = sigma * dot(direction, sourceTexels / sourceSize);
    float reach = min(ceil(s * 2.5), 60.0);
    float falloff = -0.5 / max(s * s, 1e-4);
    vec4 sum = tap(uv);
    float total = 1.0;
    for (int k = 0; k < 30; ++k) {
        float i = 1.0 + 2.0 * float(k);
        if (i > reach) break;
        float w1 = exp(i * i * falloff);
        float w2 = exp((i + 1.0) * (i + 1.0) * falloff);
        float w = w1 + w2;
        vec2 offset = stride * ((i * w1 + (i + 1.0) * w2) / w);
        sum += (tap(uv + offset) + tap(uv - offset)) * w;
        total += 2.0 * w;
    }
    float fade = mix(1.0, topAlpha, topDepth(p.y, topFadeEnd));
    fragColor = sum / total * fade * qt_Opacity;
}
