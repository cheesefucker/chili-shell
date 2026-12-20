#version 440

// One side of the border.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float dot_;
    float radius;
    vec4 fill;
    vec4 line;
    // The inside of the border: left, top, right, bottom.
    vec4 inner;
    vec2 size;
    vec2 offset;
};

void main() {
    vec2 p = (floor((qt_TexCoord0 * size + offset) / dot_) + 0.5) * dot_;
    vec2 extent = (inner.zw - inner.xy) / 2.0;
    vec2 q = abs(p - (inner.xy + inner.zw) / 2.0) - extent + radius;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
    vec4 color = d >= dot_ ? fill : d >= -0.01 ? line : vec4(0.0);
    fragColor = color * qt_Opacity;
}
