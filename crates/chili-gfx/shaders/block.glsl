// The uniforms that every field of dots has, see effects/Marks.qml.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

#define COMMON \
    mat4 qt_Matrix; \
    float qt_Opacity; \
    float dot_; \
    vec2 size; \
    vec4 back; \
    vec4 low; \
    vec4 dim; \
    vec4 ink; \
    vec4 fill; \
    vec4 hot;
