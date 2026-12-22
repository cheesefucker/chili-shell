#version 440

// A thin line between two points of the screen, smooth at any angle.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float width;
    vec4 area;
    vec2 a;
    vec2 b;
    vec4 color;
};

void main() {
    vec2 p = area.xy + qt_TexCoord0 * area.zw;
    vec2 ab = b - a;
    float k = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-4), 0.0, 1.0);
    float d = length(p - a - ab * k);
    float alpha = clamp(width * 0.5 + 0.5 - d, 0.0, 1.0);
    fragColor = vec4(color.rgb, 1.0) * color.a * alpha * qt_Opacity;
}
