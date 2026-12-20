#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"
layout(binding = 1) uniform sampler2D source;

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    float roll;
    // How far the copies go: 1 is for big letters.
    float reach;
};

#include "dots.glsl"

// Letters that leave their past behind. The copies flow away and fall apart into dots.
float letter(vec2 p) {
    return texture(source, p / size).a;
}

void main() {
    vec2 p = qt_TexCoord0 * size;
    float row = floor(p.y / 2.0) * 2.0;
    float flow = sin(row * 0.055 + time * 1.1) * 0.6 + sin(row * 0.021 - time * 0.7) * 0.6;
    float torn = random(vec2(floor(row / 4.0), floor(time * 18.0))) < roll ? (random(vec2(row, floor(time * 18.0))) - 0.5) * 60.0 * roll * reach : 0.0;
    p.x += torn;
    vec4 result = vec4(0.0);
    for (int i = 7; i > 0; i--) {
        float far = float(i);
        vec2 off = reach * vec2(far * (2.6 + flow * 2.4), far * 0.9 * sin(time * 0.5));
        if (letter(p - off) > 0.5 && dither(here(), 0.78 - far * 0.09))
            result = vec4(mix(hot.rgb, dim.rgb, (far - 1.0) / 6.0), 1.0);
    }
    float front = letter(p);
    // Cut by the lines of the screen.
    front *= mod(row, 6.0) < 4.0 ? 1.0 : 0.35;
    result = mix(result, vec4(ink.rgb, 1.0), front);
    fragColor = result * qt_Opacity;
}
