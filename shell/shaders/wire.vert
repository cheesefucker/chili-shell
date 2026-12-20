#version 440
#extension GL_GOOGLE_include_directive : require

// A strip that is bent along the wire, so that nothing is counted anew when an end moves.
layout(location = 0) in vec4 qt_Vertex;
layout(location = 1) in vec2 qt_MultiTexCoord0;
layout(location = 0) out vec2 qt_TexCoord0;

#include "wire.glsl"

void main() {
    float t = qt_MultiTexCoord0.x, u = 1.0 - t, side = (qt_MultiTexCoord0.y * 2.0 - 1.0) * room;
    vec2 p = u * u * u * ends.xy + 3.0 * u * u * t * pulls.xy + 3.0 * u * t * t * pulls.zw + t * t * t * ends.zw;
    vec2 way = u * u * (pulls.xy - ends.xy) + 2.0 * u * t * (pulls.zw - pulls.xy) + t * t * (ends.zw - pulls.zw);
    way /= max(length(way), 0.001);
    vec2 across = vec2(-way.y, way.x);
    vec2 off = 3.0 * u * t * astray * vec2(u - t, 1.0);
    qt_TexCoord0 = vec2(dot(off, across), side);
    gl_Position = qt_Matrix * vec4(p + across * side, 0.0, 1.0);
}
