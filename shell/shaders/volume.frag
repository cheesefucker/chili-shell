#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float open_;
};

#include "dots.glsl"

// Marks along the edge of the screen for the volume, from the bottom to the top.
void main() {
    vec2 p = here(), a = area();
    float i = floor((a.y - 1.0 - p.y) / 5.0), rows = floor(a.y / 5.0), at = level * (rows - 1.0);
    float far = (i - at) / 6.0, g = exp(-far * far);
    float wide = floor((3.0 + 24.0 * g) * open_), x = a.x - 1.0 - p.x;
    vec4 result = vec4(0.0);
    if (mod(a.y - 1.0 - p.y, 5.0) < 3.0 && x < wide)
        result = i <= at ? vec4(i / rows > 0.85 ? hot.rgb : mix(dim.rgb, fill.rgb, step(0.3, g)), 1.0) : dither(p, 0.5) ? vec4(dim.rgb, 1.0) : vec4(0.0);
    if (abs(p.y - (a.y - 2.0 - at * 5.0)) < 1.0 && x < 34.0 * open_)
        result = vec4(hot.rgb, 1.0);
    fragColor = result * qt_Opacity;
}
