#version 440

// CSS box-shadow for a rounded box (Settings' controls, docs/qml-dock-port.md
// slice 7): a Gaussian of sigma = blur / 2 over the box offset and grown by
// the spread. An outer shadow is clipped to outside the box and an inset one
// to inside it, as CSS paints them, so translucent boxes stay clear.
// Rounded-box blur after Evan Wallace's closed form along x (erf), sampled
// along y. Coordinates are logical px in the effect item.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 itemSize;
    vec4 area;       // the element's border box: x, y, width, height
    float radius;    // its corner radius
    vec2 offset;
    float blur;
    float spread;
    float inset;     // 0 outer, 1 inset
    vec4 color;      // premultiplied, as ShaderEffect passes colours
};

const float PI = 3.14159265;

float gaussian(float x, float sigma) {
    return exp(-(x * x) / (2.0 * sigma * sigma)) / (sqrt(2.0 * PI) * sigma);
}

vec2 erf2(vec2 x) {
    vec2 s = sign(x), a = abs(x);
    x = 1.0 + (0.278393 + (0.230389 + 0.078108 * (a * a)) * a) * a;
    x *= x;
    return s - s / (x * x);
}

float shadowX(float x, float y, float sigma, float corner, vec2 half_) {
    float delta = min(half_.y - corner - abs(y), 0.0);
    float curved = half_.x - corner + sqrt(max(0.0, corner * corner - delta * delta));
    vec2 integral = 0.5 + 0.5 * erf2((x + vec2(-curved, curved)) * (sqrt(0.5) / sigma));
    return integral.y - integral.x;
}

// Coverage of a rounded box: signed distance, antialiased over a device px.
float sdBox(vec2 p, vec2 center, vec2 half_, float corner) {
    vec2 q = abs(p - center) - half_ + corner;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - corner;
}

float coverage(vec2 p, vec2 center, vec2 half_, float corner) {
    float d = sdBox(p, center, half_, corner);
    float aa = max(fwidth(d), 1e-4);
    return clamp(0.5 - d / aa, 0.0, 1.0);
}

float blurredBox(vec2 p, vec2 center, vec2 half_, float corner, float sigma) {
    if (sigma < 0.05) return coverage(p, center, half_, corner);
    p -= center;
    float low = p.y - half_.y;
    float high = p.y + half_.y;
    float start = clamp(-3.0 * sigma, low, high);
    float end = clamp(3.0 * sigma, low, high);
    float step_ = (end - start) / 6.0;
    float y = start + step_ * 0.5;
    float value = 0.0;
    for (int i = 0; i < 6; i++) {
        value += shadowX(p.x, p.y - y, sigma, corner, half_) * gaussian(y, sigma) * step_;
        y += step_;
    }
    return value;
}

void main() {
    vec2 p = qt_TexCoord0 * itemSize;
    vec2 center = area.xy + area.zw * 0.5;
    vec2 half_ = area.zw * 0.5;
    float sigma = blur * 0.5;
    float grown = inset > 0.5 ? -spread : spread;
    vec2 shadowHalf = max(half_ + grown, vec2(0.0));
    float shadowCorner = radius > 0.0 ? clamp(radius + grown, 0.0, min(shadowHalf.x, shadowHalf.y)) : 0.0;
    float shape = blurredBox(p, center + offset, shadowHalf, shadowCorner, sigma);
    float inside = coverage(p, center, half_, min(radius, min(half_.x, half_.y)));
    float a = inset > 0.5 ? (1.0 - shape) * inside : shape * (1.0 - inside);
    fragColor = color * a * qt_Opacity;
}
