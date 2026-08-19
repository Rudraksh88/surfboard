#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float intensity;
};

layout(binding = 1) uniform sampler2D source;

// Zero alpha turns Qt Quick's fixed premultiplied src-over composition into
// plus-lighter: dst = src.rgb + dst * (1 - 0).
void main()
{
    vec4 c = texture(source, qt_TexCoord0);
    fragColor = vec4(c.rgb * qt_Opacity * intensity, 0.0);
}
