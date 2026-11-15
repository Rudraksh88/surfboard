#version 440
// A window button (popup.qml WindowButton): a disc of vibrant light with its
// glyph cut out, so the popup's glass shows through the glyph. The light is
// the title's: white at `level`, carrying `gain` times its alpha in
// premultiplied rgb (more light than its coverage hides), so it brightens the
// glass behind rather than covering it.
//
// Glyphs are drawn in the button's 16-unit box; the item extends one unit
// past it on every side so the disc's antialiased edge is never cut off.
// Proportions follow macOS's traffic lights (reference shots, 2026-11-06):
// zoom triangles with their hypotenuses 0.107 of the diameter either side of
// the centre, corners 0.219 of it out (0.225 in the reference read a touch
// heavy beside the cross); restore's touch at the centre.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float glyph; // 0 close, 1 minimize, 2 maximize, 3 restore, 4 unminimize
    float level;
    float gain;
};

float segment(vec2 p, vec2 a, vec2 b, float halfWidth)
{
    vec2 pa = p - a, ba = b - a;
    float h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - halfWidth;
}

// Signed distance to a triangle: Inigo Quilez's sdTriangle, MIT
// (iquilezles.org, 2D distance functions; see REUSE.toml).
float triangle(vec2 p, vec2 p0, vec2 p1, vec2 p2)
{
    vec2 e0 = p1 - p0, e1 = p2 - p1, e2 = p0 - p2;
    vec2 v0 = p - p0, v1 = p - p1, v2 = p - p2;
    vec2 pq0 = v0 - e0 * clamp(dot(v0, e0) / dot(e0, e0), 0.0, 1.0);
    vec2 pq1 = v1 - e1 * clamp(dot(v1, e1) / dot(e1, e1), 0.0, 1.0);
    vec2 pq2 = v2 - e2 * clamp(dot(v2, e2) / dot(e2, e2), 0.0, 1.0);
    float s = sign(e0.x * e2.y - e0.y * e2.x);
    vec2 d = min(min(vec2(dot(pq0, pq0), s * (v0.x * e0.y - v0.y * e0.x)),
                     vec2(dot(pq1, pq1), s * (v1.x * e1.y - v1.y * e1.x))),
                 vec2(dot(pq2, pq2), s * (v2.x * e2.y - v2.y * e2.x)));
    return -sqrt(d.x) * sign(d.y);
}

float glyphDistance(vec2 p)
{
    const float stroke = 0.8; // half the 1.6 unit stroke
    if (glyph < 0.5) // close: one cross, its strokes unioned (no double-up)
        return min(segment(p, vec2(5.4), vec2(10.6), stroke),
                   segment(p, vec2(10.6, 5.4), vec2(5.4, 10.6), stroke));
    if (glyph < 1.5) // minimize
        return segment(p, vec2(4.6, 8.0), vec2(11.4, 8.0), stroke);
    if (glyph < 2.5) // maximize: two corner triangles pointing out
        return min(triangle(p, vec2(4.5), vec2(9.8, 4.5), vec2(4.5, 9.8)),
                   triangle(p, vec2(11.5), vec2(6.2, 11.5), vec2(11.5, 6.2)));
    if (glyph < 3.5) // restore: pointing in, corners meeting at the centre
        return min(triangle(p, vec2(7.85), vec2(3.4, 7.85), vec2(7.85, 3.4)),
                   triangle(p, vec2(8.15), vec2(12.6, 8.15), vec2(8.15, 12.6)));
    // unminimize: an up chevron as wide as the minimize bar, centred (a
    // triangle over the bar read as eject, a chevron over it as home)
    return min(segment(p, vec2(4.6, 9.7), vec2(8.0, 6.3), stroke),
               segment(p, vec2(8.0, 6.3), vec2(11.4, 9.7), stroke));
}

float coverage(float d)
{
    return clamp(0.5 - d / max(fwidth(d), 1e-4), 0.0, 1.0);
}

void main()
{
    vec2 p = qt_TexCoord0 * 18.0 - 1.0;
    float disc = coverage(length(p - vec2(8.0)) - 8.0);
    float cut = coverage(glyphDistance(p));
    float a = level * disc * (1.0 - cut);
    fragColor = vec4(vec3(gain * a), a) * qt_Opacity;
}
