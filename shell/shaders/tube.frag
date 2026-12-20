#version 440
#extension GL_GOOGLE_include_directive : require

// The glass that everything is seen through: lines, the mask, glow, colours that run apart,
// waves and faults.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(binding = 1) uniform sampler2D source;

#include "tube.glsl"

float random(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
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
        fragColor = vec4(dim.rgb, 1.0) * light * old.a * 0.42 / ghost * qt_Opacity;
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
    vec2 at = (p + shift) / size;
    vec2 off = vec2(apart + (0.35 + 0.9 * strong) * crt, 0.0) / size;
    vec4 middle = texture(source, at);
    vec3 color = vec3(texture(source, at - off).r, middle.g, texture(source, at + off).b);
    float there = max(middle.a, max(texture(source, at - off).a, texture(source, at + off).a) * step(0.5, apart));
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
        color *= mix(1.0, 1.0 - line * (0.4 - 0.2 * light + 0.12 * strong), crt);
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
    fragColor = vec4(min(color, vec3(there)), there) * qt_Opacity;
}
