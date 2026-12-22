#version 440
#extension GL_GOOGLE_include_directive : require

// Lines of a popup that are far from the hand come later, and the picture opens like on an
// old screen: first a line, then the rest.
layout(location = 0) in vec4 qt_Vertex;
layout(location = 1) in vec2 qt_MultiTexCoord0;
layout(location = 0) out vec2 qt_TexCoord0;

#include "tube.glsl"

vec2 late(float i) {
    int n = int(clamp(i, 0.0, 7.0));
    return vec2(trail[n % 4][n / 4], trail[n % 4][n / 4 + 2]);
}

void main() {
    qt_TexCoord0 = qt_MultiTexCoord0;
    vec2 p = qt_MultiTexCoord0 * size;
    float far = abs(p.y - grip) / 60.0 + ghost * 2.4;
    vec2 lag = mix(late(floor(far)), late(floor(far) + 1.0), fract(min(far, 7.0)));
    vec4 at = qt_Vertex;
    at.xy = size * 0.5 + (at.xy - size * 0.5) * vec2(wide, tall) + lag;
    gl_Position = qt_Matrix * at;
}
