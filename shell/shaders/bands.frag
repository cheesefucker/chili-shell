#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float power;
    float time;
    float count;
};

#include "dots.glsl"

// Columns of blocks that jump with the sound.
void main() {
    vec2 p = here(), a = area();
    float i = floor(p.x / 6.0), j = floor((a.y - 1.0 - p.y) / 4.0), rows = floor(a.y / 4.0);
    float v = max(0.05, noise(vec2(i * 0.8, time * 7.0)) * (1.35 - i / count * 0.8) * power);
    bool lit = i < count && mod(p.x, 6.0) < 5.0 && mod(a.y - 1.0 - p.y, 4.0) < 3.0 && v * rows > j;
    vec3 color = j > rows * 0.7 ? hot.rgb : j > rows * 0.4 ? ink.rgb : dim.rgb;
    fragColor = lit ? vec4(color, 1.0) * qt_Opacity : vec4(0.0);
}
