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
};

#include "dots.glsl"

vec3 look(vec2 p, vec2 a) {
    return texture(source, place.xy + (p + 0.5) / a * place.zw).rgb;
}

float light(vec2 p, vec2 a) {
    return dot(look(p, a), vec3(0.3, 0.59, 0.11));
}

void main() {
    vec2 p = here(), a = area();
    vec2 rim = min(p, a - 1.0 - p);
    float edge = min(rim.x, rim.y);
    vec4 result = vec4(0.0);
    if (kind > 1.5 && edge > 0.5) {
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
        result = vec4(color, 1.0);
    }
    float arm = clamp(floor(min(a.x, a.y) / 4.0), 2.0, 9.0);
    bool corner = rim.x < arm && rim.y < arm;
    vec3 tone = lit > 0.5 ? hot.rgb : fill.rgb;
    bool whole = kind < 0.5 || kind > 1.5;
    if (edge < 0.5 && (whole || corner) || edge < 1.5 && corner)
        result = vec4(tone, 1.0);
    // A dark line inside keeps the frame visible on a light picture.
    else if (edge < 1.5 && whole || edge < 2.5 && corner)
        result = vec4(back.rgb, 1.0) * 0.65 + result * 0.35;
    fragColor = result * qt_Opacity;
}
