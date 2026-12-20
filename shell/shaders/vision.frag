#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(binding = 1) uniform sampler2D source;

layout(std140, binding = 0) uniform buf {
    COMMON
    // The part of the picture under the frame: left, top, width, height.
    vec4 place;
    // 0 a frame, 1 corners, 2 negative, 3 blocks, 4 dots of the palette, 5 outlines, 6 nearer.
    float kind;
    float lit;
    // Around the frame, for its light.
    float room;
    float corner;
};

#include "dots.glsl"

vec3 look(vec2 p, vec2 a) {
    return texture(source, place.xy + (p + 0.5) / a * place.zw).rgb;
}

float light(vec2 p, vec2 a) {
    return dot(look(p, a), vec3(0.3, 0.59, 0.11));
}

void main() {
    vec2 whole = size - 2.0 * room, q = qt_TexCoord0 * size - room;
    vec2 p = floor(q / dot_), a = floor(whole / dot_ + 0.5);
    // Like the edge of a panel: how far it is, around the corners.
    float round_ = min(corner, min(whole.x, whole.y) * 0.5);
    vec2 c = abs(q - whole * 0.5) - whole * 0.5 + round_;
    float away = length(max(c, 0.0)) + min(max(c.x, c.y), 0.0) - round_;
    vec4 result = vec4(0.0);
    if (kind > 1.5 && away < 0.0) {
        vec3 color;
        if (kind < 2.5) {
            color = 1.0 - look(p, a);
        } else if (kind < 3.5) {
            vec2 block = floor(p / 8.0) * 8.0;
            color = (look(block + 2.0, a) + look(block + vec2(6, 2), a) + look(block + vec2(2, 6), a) + look(block + 6.0, a)) / 4.0;
        } else if (kind < 4.5) {
            color = shade(light(p, a), bayer(p));
        } else if (kind < 5.5) {
            float far = length(vec2(light(p + vec2(1, 0), a) - light(p - vec2(1, 0), a), light(p + vec2(0, 1), a) - light(p - vec2(0, 1), a)));
            color = far > 0.14 ? fill.rgb : back.rgb;
        } else {
            color = look(floor((p - a / 2.0) / 2.0) + a / 2.0, a);
        }
        result = vec4(color, 1.0) * clamp(-away, 0.0, 1.0);
    }
    // Only the corners of some are drawn.
    vec2 rim = min(q, whole - q);
    float arm = clamp(min(whole.x, whole.y) * 0.3, round_ + 4.0, 44.0);
    float there = kind > 0.5 && kind < 1.5 ? 1.0 - smoothstep(arm - 6.0, arm, max(rim.x, rim.y)) : 1.0;
    // The colour changes on its way around.
    float way = 0.5 + 0.5 * sin((q.x + q.y) * 0.011 + q.x / whole.x * 2.0);
    vec3 tone = lit > 0.5 ? mix(hot.rgb, ink.rgb, way * 0.55) : mix(dim.rgb, ink.rgb, 0.35 + 0.65 * way);
    // Dark around the line, so that it is seen on a light picture.
    result = mix(result, vec4(back.rgb, 1.0), 0.55 * there * (1.0 - smoothstep(1.0, 5.0, abs(away + 1.0))));
    float line = clamp(1.6 - abs(away + 1.0), 0.0, 1.0) * there;
    result = mix(result, vec4(tone, 1.0), line);
    result.rgb += tone * 0.38 * there * exp(-abs(away + 1.0) / 4.5) * (1.0 - line);
    fragColor = result * qt_Opacity;
}
