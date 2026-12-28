#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

// A knob with its marks around: those up to where it stands are lit.
layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    float at;
    float count;
    float grab;
};

#include "dots.glsl"

const float TURN = 6.2831853;

void main() {
    vec2 c = area() * 0.5, d = here() + 0.5 - c, p = here();
    float r = length(d), R = floor(c.x) - 1.0, body = R - 6.0 + grab;
    // From the lower left over the top to the lower right.
    float a = atan(d.x, -d.y) / TURN, way = (at - 0.5) * 0.75;
    vec4 result = vec4(0.0);
    float part = a / 0.75 + 0.5, last = max(count - 1.0, 1.0);
    float mark = floor(part * last + 0.5);
    if (r > R - 3.0 && r <= R && mark >= 0.0 && mark <= last && abs(part - mark / last) * 0.75 * TURN * r < 1.1)
        result = vec4(mark / last <= at + 0.001 ? fill.rgb : low.rgb, 1.0);
    // The edge has teeth, and they turn with it.
    float teeth = 0.8 * step(0.5, fract((a - way) * 24.0));
    if (r <= body - teeth) {
        float light = 0.42 - 0.3 * dot(d / max(body, 1.0), normalize(vec2(0.5, 0.86)));
        light += 0.16 * step(body * 0.72, r) - 0.1 * step(abs(r - body * 0.72), 0.7);
        result = vec4(dither(p, light + 0.15 * grab) ? dim.rgb : low.rgb, 1.0);
        if (r > body - teeth - 1.0)
            result = vec4(mix(dim.rgb, ink.rgb, grab), 1.0);
        vec2 to = vec2(sin(way * TURN), -cos(way * TURN));
        float along = dot(d, to), off = abs(dot(d, vec2(-to.y, to.x)));
        if (off < 1.1 && along > body * 0.35 && along < body - 1.5)
            result = vec4(hot.rgb, 1.0);
    }
    fragColor = result * qt_Opacity;
}
