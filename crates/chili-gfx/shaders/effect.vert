#version 440

// The vertex shader of every effect, as Qt has it: the matrix comes in the block of the fragment.
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
};

layout(push_constant) uniform Push {
    vec2 size;
} push;

layout(location = 0) out vec2 qt_TexCoord0;

void main() {
    vec2 corner = vec2(gl_VertexIndex & 1, gl_VertexIndex >> 1);
    qt_TexCoord0 = corner;
    gl_Position = qt_Matrix * vec4(corner * push.size, 0.0, 1.0);
}
