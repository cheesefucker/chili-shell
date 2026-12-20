#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    float power;
    float count;
};

#include "dots.glsl"

// Columns that jump with the sound, and the light that falls from them.
void main() {
    vec2 p = here(), a = area();
    float i = floor(p.x / 4.0), floor_ = floor(a.y * 0.72);
    bool below = p.y > floor_;
    float up = below ? (p.y - floor_) * 2.2 : floor_ - p.y;
    float v = max(0.03, noise(vec2(i * 0.8, time * 7.0)) * (1.35 - i / count * 0.8) * power) * floor_;
    vec4 result = vec4(0.0);
    if (i < count && mod(p.x, 4.0) < 3.0 && up <= v && mod(p.y, 2.0) < 1.0 && (!below || dither(p, 0.5 - up / floor_ * 0.5)))
        result = vec4(below ? low.rgb : up > floor_ * 0.62 ? hot.rgb : up > v - 3.0 ? ink.rgb : dim.rgb, 1.0);
    fragColor = result * qt_Opacity;
}
