#version 440

// A rounded plate filled up to the level with something that splashes.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float radius;
    float level;
    float splash;
    vec4 plate;
    vec4 fill;
    vec2 size;
    float time;
};

void main() {
    vec2 p = qt_TexCoord0 * size - size / 2.0;
    vec2 q = abs(p) - size / 2.0 + radius;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
    float top = size.y * (0.5 - level) + sin(p.x / size.x * 7.2 + time * 7.0) * splash;
    float wet = level > 0.005 ? clamp(0.5 + (p.y - top) / max(fwidth(p.y), 0.0001), 0.0, 1.0) : 0.0;
    vec4 color = mix(plate, fill, wet);
    fragColor = color * clamp(0.5 - d / max(fwidth(d), 0.0001), 0.0, 1.0) * qt_Opacity;
}
