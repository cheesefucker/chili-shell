#version 440
#extension GL_GOOGLE_include_directive : require

// x: how far the second colours are from the middle here, y: how far this place is.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

#include "wire.glsl"

vec4 over(vec4 below, vec3 color, float level) {
    return vec4(color, 1.0) * level + below * (1.0 - level);
}

float line(float far, float wide) {
    return clamp(wide * 0.5 + 0.5 - abs(far), 0.0, 1.0);
}

void main() {
    float side = qt_TexCoord0.y, apart = qt_TexCoord0.x;
    vec4 c = vec4(0.0);
    c = over(c, tone.rgb, line(side, 14.0) * 0.1);
    c = over(c, tone.rgb, line(side, 6.0) * 0.2);
    c = over(c, vec3(1.0, 0.1, 0.5), line(side - apart, 1.5) * 0.7);
    c = over(c, vec3(0.1, 0.9, 1.0), line(side + apart, 1.5) * 0.7);
    c = over(c, tone.rgb, line(side, 2.0));
    fragColor = c * qt_Opacity;
}
