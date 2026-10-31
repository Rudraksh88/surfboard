#version 440

// One pass of the dock's CSS blur() for icon enter and exit
// (docs/qml-dock-parity.md section 11): a Gaussian of standard deviation
// `sigma` texels along `direction`, on premultiplied colour, run across and
// then down. Sigma 0 passes the texture through.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 direction;   // one texel along the pass's axis, in texture coordinates
    float sigma;      // texels
};
layout(binding = 1) uniform sampler2D source;

void main() {
    if (sigma < 0.01) {
        fragColor = texture(source, qt_TexCoord0) * qt_Opacity;
        return;
    }
    int radius = min(int(ceil(3.0 * sigma)), 96);
    float k = -0.5 / (sigma * sigma);
    vec4 sum = texture(source, qt_TexCoord0);
    float total = 1.0;
    for (int i = 1; i <= radius; ++i) {
        float w = exp(float(i * i) * k);
        vec2 offset = direction * float(i);
        sum += w * (texture(source, qt_TexCoord0 + offset) + texture(source, qt_TexCoord0 - offset));
        total += 2.0 * w;
    }
    fragColor = sum / total * qt_Opacity;
}
