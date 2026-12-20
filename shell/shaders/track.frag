#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float grab;
    float beat;
    float time;
    float seed;
    float arrive;
};

#include "marks.glsl"

// The position in a track: bars that bounce for what has been played, hatch for the rest.
void main() {
    vec4 glow;
    vec2 p = warp(qt_TexCoord0 * size, glow);
    vec4 result = vec4(0.0);
    float at = level * size.x, middle = size.y / 2.0;
    float i = floor(p.x / 10.0), x = i * 10.0 + 5.0;
    if (x > 0.0 && x < size.x) {
        float shape = 0.2 + 0.8 * abs(sin(i * 0.45 + seed) * cos(i * 0.9 + 1.0 + seed * 2.0));
        float bounce = 1.0 - 0.4 * beat + 0.4 * beat * sin(time * 7.0 + i * 1.3) * sin(time * 3.1 + i * 0.4);
        float far = (x - at) / 30.0;
        float lens = exp(-far * far);
        float h = (0.12 + 0.6 * shape * bounce + 0.25 * lens * grab) * clamp(arrive * 1.5 - i * 0.013, 0.0, 1.2);
        h = clamp(h * size.y, 6.0, size.y);
        if (x <= at) {
            float d = box(p - vec2(x, middle), vec2(4.0, h / 2.0), 4.0);
            result = over(result, lit(mix(fill.rgb, ink.rgb, smoothstep(0.4, 0.6, lens)), glow), soft(d));
        } else {
            float rows = max(1.0, floor(h / 15.0 + 0.5));
            float row = clamp(floor((p.y - middle) / 15.0 + rows / 2.0), 0.0, rows - 1.0);
            float y = middle + (row - (rows - 1.0) / 2.0) * 15.0;
            result = over(result, lit(dim.rgb, glow), soft(slash(p - vec2(x, y))));
        }
    }
    float marker = box(p - vec2(at, middle), vec2(3.0, size.y * (0.46 + 0.04 * grab)), 3.0);
    result = over(result, hot.rgb, soft(marker));
    fragColor = result * qt_Opacity;
}
