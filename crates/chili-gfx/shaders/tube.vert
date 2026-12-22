#version 440
#extension GL_GOOGLE_include_directive : require

// The picture opens from its middle like on an old screen, turns to the pointer, and when it
// moves, its lines far from the hand come later and light stays behind.
layout(location = 0) in vec4 qt_Vertex;
layout(location = 1) in vec2 qt_MultiTexCoord0;
layout(location = 0) out vec2 qt_TexCoord0;

#include "tube.glsl"

layout(push_constant) uniform Push {
    // As it is drawn; `size` is the same before it is made smaller or larger.
    vec2 drawn;
} push;

vec2 late(float i) {
    int n = int(clamp(i, 0.0, 7.0));
    return vec2(trail[n % 4][n / 4], trail[n % 4][n / 4 + 2]);
}

void main() {
    vec2 uv = qt_MultiTexCoord0;
    vec2 lag;
    vec2 more = vec2(1.0);
    if (ghost > 0.0) {
        // The streak lies between the picture and where it was, see tube.frag.
        vec2 way = vec2(trail[1][1], trail[1][3]);
        lag = way * 0.5;
        more += abs(way) / size;
    } else {
        // Round at the hand, or there would be a corner.
        float far = min((length(vec2(uv.y * size.y - grip, 40.0)) - 40.0) / 60.0, 7.0);
        lag = mix(late(floor(far)), late(floor(far) + 1.0), fract(far));
    }
    qt_TexCoord0 = 0.5 + (uv - 0.5) * more;
    vec2 zoom = push.drawn / size;
    vec2 v = (uv - 0.5) * push.drawn * more * vec2(wide, tall) - pivot * zoom;
    float deep = 1.0 + dot(v, sin(tilt)) / 1024.0;
    vec2 at = push.drawn * 0.5 + pivot * zoom + v * cos(tilt) / deep + lag;
    vec4 place = qt_Matrix * vec4(at, 0.0, 1.0);
    // With its depth the picture on it is seen right.
    gl_Position = vec4(place.xyz * deep, place.w * deep);
}
