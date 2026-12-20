#version 440

// The canvas that nodes are dragged over: dots where they snap, every fourth one brighter.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    vec4 back;
    vec4 ink;
};

float random(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

void main() {
    vec2 p = qt_TexCoord0 * size;
    vec2 cell = floor(p / 16.0 + 0.5);
    float far = length(p - cell * 16.0);
    bool main_ = mod(cell.x, 4.0) < 0.5 && mod(cell.y, 4.0) < 0.5;
    float dot_ = clamp((main_ ? 1.8 : 1.1) - far + 0.5, 0.0, 1.0) * (main_ ? 0.8 : 0.4);
    fragColor = mix(vec4(back.rgb, 1.0) * 0.45, vec4(ink.rgb, 1.0), dot_) * qt_Opacity;
    fragColor.rgb += (random(floor(p)) - 0.5) * 0.1 * qt_Opacity;
    fragColor.rgb = clamp(fragColor.rgb, 0.0, 1.0);
}
