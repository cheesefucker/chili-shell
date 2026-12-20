#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float grab;
};

#include "dots.glsl"

// Brightness: the rays of a sun over the horizon reach as far as the level.
void main() {
    vec2 p = here(), a = area();
    vec2 middle = vec2(floor(a.x / 2.0), a.y - 7.0);
    float most = min(a.x / 2.0 - 4.0, middle.y), disc = floor(most * 0.3 + grab * 2.0);
    vec2 d = p - middle;
    float far = length(d);
    vec4 result = vec4(0.0);
    if (d.y < 0.0) {
        float k = atan(d.y, d.x) / 3.14159 * 24.0, ray = floor(k + 0.5);
        float reach = disc + 3.0 + (most - disc - 3.0) * clamp(level, 0.0, 1.05) * (mod(ray, 2.0) < 0.5 ? 1.0 : 0.82);
        bool on = abs(k - ray) / 24.0 * 3.14159 * far < 1.1 && far > disc + 3.0;
        if (on && far < reach)
            result = vec4(far > reach - 4.0 ? hot.rgb : fill.rgb, 1.0);
        else if (on && far < most && dither(p, 0.4))
            result = vec4(low.rgb, 1.0);
        if (far < disc && (dither(p, 0.55 + 0.6 * (1.0 + d.y / disc)) || far > disc - 1.5))
            result = vec4(fill.rgb, 1.0);
    }
    if (p.y >= a.y - 5.0 && p.y < a.y - 1.0 && mod(p.x, 4.0) < 3.0)
        result = p.x / a.x < level ? vec4(fill.rgb, 1.0) : dither(p, 0.5) ? vec4(dim.rgb, 1.0) : vec4(0.0);
    fragColor = result * qt_Opacity;
}
