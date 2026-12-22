#version 440

// One side of the border.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float radius;
    vec4 fill;
    // The inside of the border: left, top, right, bottom.
    vec4 inner;
    vec2 size;
    vec2 offset;
};

float random(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

void main() {
    vec2 p = qt_TexCoord0 * size + offset;
    vec2 extent = (inner.zw - inner.xy) / 2.0;
    vec2 q = abs(p - (inner.xy + inner.zw) / 2.0) - extent + radius;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
    vec3 color = clamp(fill.rgb + (random(floor(p)) - 0.5) * 0.11, 0.0, 1.0);
    fragColor = vec4(color, 1.0) * clamp(d + 0.5, 0.0, 1.0) * qt_Opacity;
}
