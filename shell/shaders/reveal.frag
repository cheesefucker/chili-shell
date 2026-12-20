#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float progress;
    vec2 size;
    vec4 edge;
};

layout(binding = 1) uniform sampler2D source;

// A new picture comes as blocks that grow from the middle to the corners.
void main() {
    vec2 p = qt_TexCoord0 * size;
    float pitch = 36.0;
    vec2 cell = (floor(p / pitch) + 0.5) * pitch;
    float far = length(cell - size / 2.0) / length(size / 2.0);
    float k = clamp((progress * 1.45 - far) / 0.45, 0.0, 1.0);
    k = 1.0 - (1.0 - k) * (1.0 - k);
    vec2 q = abs(p - cell) - pitch / 2.0 * k * 1.02;
    float r = 10.0 * (1.0 - k);
    float d = length(max(q + r, 0.0)) + min(max(q.x, q.y) + r, 0.0) - r;
    float shown = k >= 1.0 ? 1.0 : clamp(0.5 - d, 0.0, 1.0) * step(0.01, k);
    vec3 color = mix(edge.rgb, texture(source, qt_TexCoord0).rgb, smoothstep(0.25, 0.9, k));
    fragColor = vec4(color, 1.0) * shown * qt_Opacity;
}
