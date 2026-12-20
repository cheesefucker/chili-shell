#version 440
#extension GL_GOOGLE_include_directive : require

// The glass that everything is seen through: lines, the mask, glow, colours that run apart,
// waves and faults. Panels also get grain, flares and colours that flow.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(binding = 1) uniform sampler2D source;

#include "tube.glsl"

float random(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

vec3 turn(vec3 c, float angle) {
    const vec3 k = vec3(0.57735);
    return c * cos(angle) + cross(k, c) * sin(angle) + k * dot(k, c) * (1.0 - cos(angle));
}

float rich(vec3 c) {
    float high = max(c.r, max(c.g, c.b));
    return (high - min(c.r, min(c.g, c.b))) / max(high, 0.05) * smoothstep(0.25, 0.7, high);
}

// What shines: colours a lot, white a little.
vec3 shine(vec2 at) {
    vec3 c = texture(source, at).rgb;
    return c * (0.08 + rich(c));
}

// Slow streams that bend each other.
float flow(vec2 p) {
    vec2 q = p * 0.011;
    for (int i = 0; i < 4; i++)
        q += vec2(sin(q.y * 1.6 + time * 0.31 + float(i)), cos(q.x * 1.4 - time * 0.23 + float(i) * 2.0)) * 0.8;
    return sin(q.x + q.y);
}

void ripple(vec4 wave, vec4 tone, vec2 p, inout vec2 shift, inout vec3 tint, inout float apart) {
    if (wave.w <= 0.0)
        return;
    vec2 away = p - margin - wave.xy;
    float far = max(length(away), 1.0);
    float k = far - wave.z * 620.0;
    if (abs(k) >= 66.0)
        return;
    float g = cos(k / 66.0 * 1.5708);
    g *= g * wave.w * exp(-wave.z * 2.8);
    shift -= away / far * g * 12.0;
    tint += tone.rgb * g * 0.5;
    apart += g * 3.0;
}

void main() {
    vec2 p = qt_TexCoord0 * size;
    if (ghost > 0.0) {
        // What the phosphor still remembers.
        vec4 old = texture(source, qt_TexCoord0);
        float light = max(old.r, max(old.g, old.b));
        vec3 tone = psy > 0.0 ? abs(turn(dim.rgb, ghost * 1.4 + time)) : dim.rgb;
        fragColor = vec4(tone, 1.0) * light * old.a * 0.42 / ghost * qt_Opacity;
        return;
    }
    vec2 shift = vec2(0.0);
    vec3 tint = vec3(0.0);
    float apart = 0.0;
    ripple(wave0, tone0, p, shift, tint, apart);
    ripple(wave1, tone1, p, shift, tint, apart);
    ripple(wave2, tone2, p, shift, tint, apart);
    float row = floor(p.y / dot_ / 2.0);
    if (jolt > 0.01) {
        float torn = random(vec2(floor(row / 5.0), floor(seed * 24.0)));
        if (torn > 1.0 - jolt * 0.45) {
            float far = (random(vec2(row, floor(seed * 24.0))) - 0.5) * 60.0 * jolt;
            shift.x += far;
            apart += abs(far) * 0.22;
        }
        // Blocks that were read from a wrong place.
        vec2 block = floor(p / dot_ / vec2(36.0, 10.0));
        float lost = random(block + floor(seed * 9.0));
        if (lost > 1.0 - jolt * 0.06) {
            shift += (vec2(random(block + 3.0), random(block + 8.0)) - 0.5) * vec2(160.0, 60.0);
            apart += 6.0;
        }
    }
    if (gauss > 0.001) {
        shift += vec2(sin(p.y * 0.02 + gauss * 34.0), cos(p.x * 0.017 + gauss * 27.0)) * gauss * gauss * 26.0;
        apart += gauss * 8.0;
    }
    apart += min(6.0, rush * 0.004) * psy;
    vec2 at = (p + shift) / size;
    vec2 off = vec2(apart + (0.35 + 0.9 * strong) * crt + 0.45 * psy, 0.0) / size;
    vec4 middle = texture(source, at);
    vec3 color = vec3(texture(source, at - off).r, middle.g, texture(source, at + off).b);
    float there = max(middle.a, max(texture(source, at - off).a, texture(source, at + off).a) * step(0.5, apart));
    vec3 light_ = vec3(0.0);
    if (psy > 0.0) {
        float stream = flow(p + shift), much = rich(color);
        // Colours change along the streams, and black gets an oil film.
        color = max(turn(color, stream * 1.15 * much * psy), 0.0) * (1.0 + 0.3 * much * stream);
        vec3 film = 0.5 + 0.5 * cos(vec3(0.0, 2.1, 4.2) + stream * 2.4 + p.y * 0.004 + time * 0.2);
        color += film * (0.035 + 0.06 * max(0.0, stream)) * psy * psy * there * (1.0 - max(color.r, max(color.g, color.b)));
        for (int i = 0; i < 8; i++) {
            float angle = float(i) * 0.7854 + 0.4;
            vec2 d = vec2(cos(angle), sin(angle)) / size;
            light_ += shine(at + d * 5.0) * 0.06 + shine(at + d * 14.0) * 0.045 + shine(at + d * 27.0) * 0.02;
        }
        // Flares are drawn out to the sides, and their colours fall apart.
        vec3 streak = vec3(0.0);
        for (int i = 1; i <= 9; i++) {
            float far = float(i * i) * 1.1 + float(i) * 2.0;
            float fall = exp(-float(i) * 0.3) * 0.11;
            streak += (shine(at + vec2(far, 0.0) / size) * vec3(0.5, 0.8, 1.4) + shine(at - vec2(far, 0.0) / size) * vec3(1.4, 0.6, 1.1)) * fall;
        }
        // What shines does not blind itself, or nothing could be read on it.
        light_ = max(turn(light_ + streak, stream * 0.9), 0.0) * psy * mix(1.0, 0.12 + 0.3 * (1.0 - smoothstep(0.1, 0.5, much)), there);
    }
    if (crt > 0.01) {
        vec3 glow = vec3(0.0);
        for (int i = 1; i <= 3; i++) {
            vec2 d = vec2(float(i) * 2.6) / size;
            glow += (texture(source, at + vec2(d.x, 0.0)).rgb + texture(source, at - vec2(d.x, 0.0)).rgb + texture(source, at + vec2(0.0, d.y)).rgb + texture(source, at - vec2(0.0, d.y)).rgb) * (0.1 - 0.02 * float(i));
        }
        color += glow * 0.42 * crt;
        float light = max(color.r, max(color.g, color.b));
        // The dark line is the lower half of every dot.
        float line = step(0.5, fract(p.y / dot_));
        color *= mix(1.0, 1.0 - line * (0.4 - 0.2 * light + 0.12 * strong - 0.1 * psy), crt);
        float stripe = mod(floor(p.x * ratio), 3.0);
        color *= mix(vec3(1.0), stripe < 1.0 ? vec3(1.09, 0.95, 0.95) : stripe < 2.0 ? vec3(0.95, 1.09, 0.95) : vec3(0.95, 0.95, 1.09), crt * 0.8);
        color *= 1.0 + 0.14 * crt;
        vec2 far = qt_TexCoord0 * 2.0 - 1.0;
        color *= 1.0 - strong * crt * (0.1 + 0.4 * smoothstep(0.5, 1.9, dot(far, far)));
        color += (random(floor(p * ratio)) - 0.5) * 0.035 * crt * there;
    }
    color += tint * (0.25 + dot(color, vec3(0.5))) * there;
    if (gauss > 0.001)
        color += gauss * 0.35 * there * (0.5 + 0.5 * sin(vec3(0.0, 2.0, 4.0) + p.xyx * 0.012 + gauss * 14.0));
    color = mix(color, ink.rgb * there, clamp(flash, 0.0, 1.0));
    color = min(color, vec3(there));
    if (psy > 0.0) {
        // Grain that never stays.
        vec2 bit = floor(p * ratio);
        float grain = random(bit + fract(time * 7.13) * 91.0) - 0.5;
        float rough = random(floor(bit / 2.0) + fract(time * 5.7) * 57.0) - 0.5;
        float bright = max(color.r, max(color.g, color.b));
        color += (grain * 0.2 + rough * 0.12) * (0.35 + 0.65 * smoothstep(0.0, 0.25, bright)) * (1.0 - 0.6 * smoothstep(0.6, 1.0, bright)) * there * sqrt(psy);
        color = clamp(color, 0.0, there);
        light_ *= 1.0 + grain * 1.1;
    }
    // Light goes over the edge, without covering what is there.
    fragColor = vec4(color + light_ * (1.0 - 0.5 * color), there) * qt_Opacity;
}
