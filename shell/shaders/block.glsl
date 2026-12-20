// The uniforms that every field of marks has, see effects/Field.qml.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

#define COMMON \
    mat4 qt_Matrix; \
    float qt_Opacity; \
    float shown; \
    vec2 size; \
    vec2 origin; \
    vec4 wave0; \
    vec4 wave1; \
    vec4 wave2; \
    vec4 tone0; \
    vec4 tone1; \
    vec4 tone2; \
    vec4 ink; \
    vec4 dim; \
    vec4 fill; \
    vec4 hot; \
    vec3 pointer;
