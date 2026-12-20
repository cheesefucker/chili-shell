#version 440

// One side of the border. Its inner edge is a string: the displacement of 64 points along it
// comes in four matrices.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float dot_;
    float radius;
    // Between two points of the string.
    float pitch;
    float upright;
    vec4 fill;
    vec4 line;
    // The inside of the border: left, top, right, bottom.
    vec4 inner;
    vec2 size;
    vec2 offset;
    mat4 points0;
    mat4 points1;
    mat4 points2;
    mat4 points3;
};

float at(int i) {
    i = clamp(i, 0, 63);
    mat4 m = i < 16 ? points0 : i < 32 ? points1 : i < 48 ? points2 : points3;
    i %= 16;
    return m[i % 4][i / 4];
}

float string(float along) {
    float n = along / pitch;
    int i = int(floor(n));
    float t = fract(n);
    float a = at(i - 1), b = at(i), c = at(i + 1), d = at(i + 2);
    return b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
}

void main() {
    vec2 p = (floor((qt_TexCoord0 * size + offset) / dot_) + 0.5) * dot_;
    vec2 extent = (inner.zw - inner.xy) / 2.0;
    vec2 q = abs(p - (inner.xy + inner.zw) / 2.0) - extent + radius;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
    float along = upright > 0.5 ? p.y : p.x;
    d += string(along);
    float slope = (string(along + dot_) - string(along - dot_)) / (2.0 * dot_);
    float far = d / sqrt(1.0 + slope * slope);
    vec4 color = far >= dot_ ? fill : far >= -0.01 ? line : vec4(0.0);
    fragColor = color * qt_Opacity;
}
