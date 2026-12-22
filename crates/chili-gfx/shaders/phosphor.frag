#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"
layout(binding = 1) uniform sampler2D source;

layout(std140, binding = 0) uniform buf {
    COMMON
    // The room around the icon for its light.
    float room;
    // How much of the old screen there is, from 0 to 1.
    float crt;
};

vec4 at(vec2 p) {
    vec2 uv = (p - room) / (size - 2.0 * room);
    // Nothing is drawn out from the edges of the picture.
    vec2 within = step(vec2(0.0), uv) * step(uv, vec2(1.0));
    return textureLod(source, uv, 0.0) * within.x * within.y;
}

// All of the picture that is under one pixel: some icons are much larger than they are shown.
vec4 seen(vec2 p, float px) {
    vec4 sum = vec4(0.0);
    for (int y = -1; y <= 1; y++)
        for (int x = -1; x <= 1; x++)
            sum += at(p + vec2(x, y) * px / 3.0);
    return sum / 9.0;
}

// The icon of a program in its own colours, on an old screen: lines, the mask, rays that miss
// a little, and light around it.
void main() {
    vec2 p = qt_TexCoord0 * size;
    float px = max(fwidth(p.x), 1e-4);
    float side = size.x - 2.0 * room;
    float apart = max(px, side / 64.0) * 0.8 * crt;
    vec4 middle = seen(p, px);
    vec4 before = seen(p - vec2(apart, 0.0), px), after = seen(p + vec2(apart, 0.0), px);
    vec3 color = vec3(before.r, middle.g, after.b);
    float there = max(middle.a, crt > 0.0 ? max(before.a, after.a) * 0.6 : 0.0);

    // The lines and the mask belong to the screen, so they are counted in its pixels.
    vec2 spot = floor(gl_FragCoord.xy);
    float period = max(2.0, floor(side / px / 20.0 + 0.5));
    float beam = 0.5 + 0.5 * cos((spot.y + 0.5) / period * 6.28318 - 3.14159 / period);
    float light = max(color.r, max(color.g, color.b));
    color *= mix(1.0, mix(0.55, 1.12, beam) + 0.12 * light, crt);
    float stripe = mod(spot.x, 3.0);
    color *= mix(vec3(1.0), stripe < 1.0 ? vec3(1.2, 0.9, 0.9) : stripe < 2.0 ? vec3(0.9, 1.2, 0.9) : vec3(0.9, 0.9, 1.2), crt);
    color = mix(vec3(dot(color, vec3(0.3, 0.55, 0.15))), color, 1.0 + 0.25 * crt);

    vec3 glow = vec3(0.0);
    for (int i = 0; i < 16; i++) {
        float angle = float(i) * 2.39996;
        float far = sqrt((float(i) + 0.5) / 16.0) * room;
        glow += at(p + vec2(cos(angle), sin(angle)) * far).rgb * (1.0 - far / room * 0.6);
    }
    glow *= crt / 16.0;
    color = clamp(color + glow * 0.3, 0.0, 1.0) * step(0.001, there);
    // The light goes over the edge without covering what is there.
    fragColor = vec4(min(color, vec3(there)) + glow * 0.55 * (1.0 - there), there) * qt_Opacity;
}
