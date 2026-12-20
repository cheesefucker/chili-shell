#version 440

// A rounded block and the border at the right, joined like two drops. Compile with
// qsb --glsl "300 es,120,150" --hlsl 50 --msl 12 -o drop.frag.qsb drop.frag

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float radius;
    // Where the border begins.
    float edge;
    // From how far the shapes pull each other.
    float pull;
    vec4 fill;
    vec2 size;
    vec2 center;
    vec2 extent;
};

void main() {
    vec2 point = qt_TexCoord0 * size - center;
    vec2 corner = abs(point) - extent + radius;
    float block = length(max(corner, 0.0)) + min(max(corner.x, corner.y), 0.0) - radius;
    float border = edge - center.x - point.x;

    // Weaker at the ends, so that the neck gets thin before it breaks.
    float reach = max(pull * (1.0 - 0.5 * min(abs(point.y) / extent.y, 1.0)), 0.001);
    float near = max(reach - abs(block - border), 0.0) / reach;
    float distance = min(block, border) - near * near * reach * 0.25;

    float alpha = clamp(0.5 - distance / max(fwidth(distance), 0.0001), 0.0, 1.0);
    fragColor = fill * alpha * qt_Opacity;
}
