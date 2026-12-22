#version 450

layout(location = 0) in vec2 local;
layout(location = 1) in vec2 half_size;
layout(location = 2) in vec2 tex;
layout(location = 3) in vec4 fill;
layout(location = 4) in vec4 edge;
layout(location = 5) in vec4 form;
layout(location = 6) in vec4 bounds;
layout(location = 7) in vec2 place;

layout(binding = 0) uniform sampler2D picture;

layout(location = 0) out vec4 result;

float box(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

void main() {
    // Kinds: 0 a plate, 1 a mask (glyph), 2 a picture, 3 a shadow.
    float kind = form.w;
    vec2 c = clamp(place, bounds.xy, bounds.zw);
    if (c != place) {
        discard;
    }
    float radius = min(form.x, min(half_size.x, half_size.y));
    float d = box(local, half_size, radius);
    float aa = max(fwidth(d), 1e-4);
    if (kind == 1.0) {
        float a = texture(picture, tex).r;
        result = vec4(fill.rgb, 1.0) * fill.a * a;
        return;
    }
    if (kind == 3.0) {
        float soft = max(form.z, 1.0);
        float a = 1.0 - smoothstep(-soft, soft, d);
        result = vec4(fill.rgb, 1.0) * fill.a * a;
        return;
    }
    float inside = clamp(0.5 - d / aa, 0.0, 1.0);
    vec4 body = fill;
    if (kind == 2.0) {
        vec4 t = texture(picture, tex);
        body = vec4(t.rgb * fill.rgb, t.a) * fill.a;
        result = body * inside;
        return;
    }
    vec4 color = vec4(body.rgb, 1.0) * body.a;
    float width = form.y;
    if (width > 0.0) {
        float within = clamp(0.5 - (d + width) / aa, 0.0, 1.0);
        vec4 rim = vec4(edge.rgb, 1.0) * edge.a;
        color = mix(rim, color, within);
    }
    result = color * inside;
}
