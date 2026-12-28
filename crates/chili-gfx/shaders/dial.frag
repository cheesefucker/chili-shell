#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

// A day as a ring: noon is above and midnight below, and the hours go with the clock.
layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    float now;
    float near;
    float grab;
    // Where it begins and ends, in days, its lane, and what it is: 0 the main one, 1 one that comes
    // later, 2 the one that is drawn, 3 the time until the main one, 4 one that is over.
    vec4 arcs[14];
    vec4 tones[14];
};

#include "dots.glsl"

const float TURN = 6.2831853;

// How far it is from one hour to another, by the shorter way.
float apart(float a, float b) {
    return abs(fract(a - b + 0.5) - 0.5);
}

void main() {
    vec2 c = area() * 0.5, d = here() + 0.5 - c, p = here();
    float r = length(d), R = floor(c.x) - 4.0, wide = floor(R * 0.24), in_ = R - wide;
    float at = fract(atan(-d.x, d.y) / TURN);
    float arc = TURN * max(r, 1.0);
    float sun = 0.5 - 0.5 * cos(at * TURN);
    vec4 result = vec4(0.0);
    if (r <= R && r >= in_) {
        // What is gone of the day is dark.
        float level = at < now ? 0.0 : 0.04 + 0.16 * sun;
        result = vec4(dither(p, level) ? low.rgb : back.rgb, 1.0);
    }
    if (abs(r - R) < 0.6 || abs(r - in_) < 0.6)
        result = vec4(dim.rgb, 1.0);
    // The teeth outside turn while a hand holds it.
    if (r > R + 1.2 && r < R + 4.0 && fract(at * 96.0 + grab * time * 0.7) < 0.42)
        result = vec4(mix(low.rgb, dim.rgb, 0.5 + 0.5 * grab), 1.0);
    float hour = apart(at * 24.0, floor(at * 24.0 + 0.5)) / 24.0 * arc;
    float whole = mod(floor(at * 24.0 + 0.5), 6.0);
    if (hour < 0.6 && r < in_ - 2.0 && r > in_ - (whole < 0.5 ? 6.0 : 4.0))
        result = vec4(whole < 0.5 ? ink.rgb : low.rgb, 1.0);
    if (near >= 0.0 && r <= R && r >= in_ && apart(at, near) * arc < 0.6)
        result = vec4(dim.rgb, 1.0);
    for (int i = 0; i < 14; i++) {
        float from = arcs[i].x, long_ = arcs[i].y - arcs[i].x, lane = arcs[i].z, state = arcs[i].w;
        if (long_ <= 0.0)
            continue;
        float low_ = in_ + 2.0, high = R - 2.0, half_ = floor((low_ + high) * 0.5);
        if (lane > 2.5) {
            low_ = in_ - 10.0;
            high = in_ - 8.0;
        } else if (lane > 1.5)
            high = half_ - 1.0;
        else if (lane > 0.5)
            low_ = half_ + 1.0;
        float past = fract(at - from + 1.0);
        if (r < low_ || r > high || past > long_)
            continue;
        vec3 tone = tones[i].rgb;
        if (state < 0.5)
            result = vec4(at >= now || lane > 2.5 || dither(p, 0.3) ? tone : back.rgb, 1.0);
        else if (state > 3.5)
            result = vec4(dither(p, 0.5) ? low.rgb : back.rgb, 1.0);
        else if (state > 2.5)
            result = vec4(dither(p, 0.22 + 0.06 * sin(past * arc * 0.12 + time * 1.5)) ? tone : back.rgb, 1.0);
        else if (state < 1.5)
            result = vec4(dither(p, 0.45) ? tone : back.rgb, 1.0);
        else {
            // The chosen one is alive, and its ends are to be taken.
            float wave = 0.8 + 0.2 * sin(past * arc * 0.5 - time * 5.0);
            result = vec4(dither(p, wave) ? tone : ink.rgb, 1.0);
            float edge = min(past, long_ - past) * arc;
            if (edge < 5.0)
                result = vec4(edge > 1.5 && edge < 3.5 && r > low_ + 2.0 && r < high - 2.0 ? back.rgb : ink.rgb, 1.0);
        }
    }
    if (now >= 0.0 && r >= in_ - 3.0 && r <= R + 3.0 && apart(at, now) * arc < 0.75)
        result = vec4(hot.rgb, 1.0);
    fragColor = result * qt_Opacity;
}
