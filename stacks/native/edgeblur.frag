#version 440

// One pass of the Grid's scroll edges (surfaces/ScrollEdges.qml): content
// scrolling under the header blurs and fades progressively towards the panel's
// top, and, while more content remains below, a shallower strip does the same
// towards the bottom edge. Each row gets a Gaussian of its own width, run
// across the rows in the first pass and down the columns in the second, which
// also applies the fade. Rows outside the strips pass through untouched.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 direction;       // the pass's axis: (1, 0) across, (0, 1) down
    vec2 texel;           // one source texel in texture coordinates
    float itemHeight;     // logical px
    float dpr;
    float topHeight;      // the header strip: sharp at its lower edge
    float topBlur;        // Gaussian sigma at the panel's top (logical px)
    float topAlpha;       // content opacity there
    float topFadeEnd;     // share of the header strip over which the content fades
    float bottomHeight;
    float bottomBlur;
    float bottomAlpha;
    float bottomStrength; // 0 .. 1: how much content remains below
    float fade;           // 1 on the last pass
};
layout(binding = 1) uniform sampler2D source;

// How deep into each strip a row lies: 0 at its inner edge, 1 at the panel's
// (or, for the header's fade, where the fade ends).
float topDepth(float y, float end) {
    return topHeight > 0.0 ? smoothstep(0.0, end, 1.0 - y / topHeight) : 0.0;
}

float bottomDepth(float y) {
    return bottomHeight > 0.0 ? smoothstep(0.0, 1.0, 1.0 - (itemHeight - y) / bottomHeight) * bottomStrength : 0.0;
}

// A Gaussian of `sigma` device px along the pass's axis, two texels per
// bilinear fetch.
vec4 blur(vec2 uv, float sigma) {
    vec2 stride = direction * texel;
    float reach = min(ceil(sigma * 2.5), 60.0);
    float falloff = -0.5 / (sigma * sigma);
    vec4 sum = texture(source, uv);
    float total = 1.0;
    for (int k = 0; k < 30; ++k) {
        float i = 1.0 + 2.0 * float(k);
        if (i > reach) break;
        float w1 = exp(i * i * falloff);
        float w2 = exp((i + 1.0) * (i + 1.0) * falloff);
        float w = w1 + w2;
        vec2 offset = stride * ((i * w1 + (i + 1.0) * w2) / w);
        sum += (texture(source, uv + offset) + texture(source, uv - offset)) * w;
        total += 2.0 * w;
    }
    return sum / total;
}

void main() {
    float y = qt_TexCoord0.y * itemHeight;
    float bottom = bottomDepth(y);
    float sigma = (topBlur * topDepth(y, 1.0) + bottomBlur * bottom) * dpr;
    vec4 colour = sigma < 0.25 ? texture(source, qt_TexCoord0) : blur(qt_TexCoord0, sigma);
    if (fade > 0.5)
        colour *= mix(1.0, topAlpha, topDepth(y, topFadeEnd)) * mix(1.0, bottomAlpha, bottom);
    fragColor = colour * qt_Opacity;
}
