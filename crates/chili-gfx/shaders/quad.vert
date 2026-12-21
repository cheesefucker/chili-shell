#version 450

// Everything plain is one instanced quad: plates, edges, shadows, glyphs and pictures.
layout(location = 0) in vec4 rect;
layout(location = 1) in vec4 uv;
layout(location = 2) in vec4 color;
layout(location = 3) in vec4 line;
layout(location = 4) in vec4 shape;
layout(location = 5) in vec4 clip;

layout(push_constant) uniform Push {
    vec2 size;
    vec2 origin;
} push;

layout(location = 0) out vec2 local;
layout(location = 1) out vec2 half_size;
layout(location = 2) out vec2 tex;
layout(location = 3) out vec4 fill;
layout(location = 4) out vec4 edge;
layout(location = 5) out vec4 form;
layout(location = 6) out vec4 bounds;
layout(location = 7) out vec2 place;

void main() {
    vec2 corner = vec2(gl_VertexIndex & 1, gl_VertexIndex >> 1);
    // A soft shadow spills over the rectangle.
    float spill = shape.z;
    vec2 p = rect.xy - spill + corner * (rect.zw + 2.0 * spill);
    half_size = rect.zw * 0.5;
    local = p - rect.xy - half_size;
    tex = mix(uv.xy, uv.zw, (p - rect.xy) / max(rect.zw, vec2(1e-4)));
    fill = color;
    edge = line;
    form = shape;
    bounds = clip;
    place = p;
    gl_Position = vec4((p - push.origin) / push.size * 2.0 - 1.0, 0.0, 1.0);
}
