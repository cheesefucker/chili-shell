#version 440
#extension GL_GOOGLE_include_directive : require

// The picture opens from its middle like on an old screen, and leaves a streak of light behind
// when it moves.
layout(location = 0) in vec4 qt_Vertex;
layout(location = 1) in vec2 qt_MultiTexCoord0;
layout(location = 0) out vec2 qt_TexCoord0;

#include "tube.glsl"

void main() {
    qt_TexCoord0 = qt_MultiTexCoord0;
    // The streak lies between the picture and where it was, see tube.frag.
    vec2 lag = ghost > 0.0 ? vec2(trail[1][1], trail[1][3]) * 0.5 : vec2(0.0);
    vec4 at = qt_Vertex;
    at.xy = size * 0.5 + (at.xy - size * 0.5) * vec2(wide, tall) + lag;
    gl_Position = qt_Matrix * at;
}
