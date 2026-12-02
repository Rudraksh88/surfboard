#version 440

// The active dot's glow (stacks/ui/dock/DockGlow.qml): CSS box-shadow's shape
// for a round box, a disk of radius `diskRadius` convolved with a 2D Gaussian
// of standard deviation `sigma`, integrated per fragment. Strips across the
// disk (x = R sin t, half height R cos t, so the integrand stays smooth at the
// rim) each contribute the Gaussian along x times the erf band along y.
// `halfLength` stretches the disk into an upright capsule (a lit separator's
// line): each strip's band grows by it, the disk at 0.
// Exact up to the erf approximation (1.5e-7), and round at any blur:
// Qt's RectangularShadow streaked through the dot at this blur-to-size ratio.
// The glow adds light: premultiplied colour at alpha 0 (plus-lighter), so the
// dock's alpha, which shapes its icon glass blur, never sees it.
// Coordinates are logical px from the item's centre.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float reach;       // half the item's side
    float diskRadius;  // the dot's radius plus the spread
    float sigma;       // CSS blur / 2
    float strength;    // light added at full coverage
    vec4 color;        // premultiplied, as ShaderEffect passes colours
    float halfLength;  // the capsule's straight half length; 0 for a disk
};

const float PI = 3.14159265;
const int STRIPS = 16;

// Abramowitz and Stegun 7.1.26.
float erfApprox(float x) {
    float s = sign(x);
    float a = abs(x);
    float t = 1.0 / (1.0 + 0.3275911 * a);
    float y = 1.0 - ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t + 0.254829592)
        * t * exp(-a * a);
    return s * y;
}

void main() {
    vec2 p = (qt_TexCoord0 - 0.5) * (2.0 * vec2(reach, reach + halfLength));
    float inv = 1.0 / max(sigma, 1e-3);
    float value = 0.0;
    for (int i = 0; i < STRIPS; ++i) {
        float t = ((float(i) + 0.5) / float(STRIPS) - 0.5) * PI;
        float x = diskRadius * sin(t);
        float w = diskRadius * cos(t);   // the strip's width, dx = R cos t dt
        float h = w + halfLength;
        float dx = (x - p.x) * inv;
        float across = exp(-0.5 * dx * dx) * inv * 0.39894228;
        float band = 0.5 * (erfApprox((h - p.y) * inv * 0.70710678) - erfApprox((-h - p.y) * inv * 0.70710678));
        value += across * band * w;
    }
    value *= PI / float(STRIPS);
    fragColor = vec4(color.rgb * (strength * clamp(value, 0.0, 1.0)), 0.0) * qt_Opacity;
}
