#version 440

// The dot of the pen in its drop: one shape with its tail. The nodes go along the way of the
// pen from the newest place: where, how thick, and how much of its life is left there.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

const int COUNT = 24;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float glow;
    float crt;
    float core;
    vec4 area;
    vec4 hue;
    vec4 nodes[COUNT];
};

void over(inout vec4 under, vec3 color, float alpha) {
    under = vec4(color, 1.0) * alpha + under * (1.0 - alpha);
}

void main() {
    vec2 p = area.xy + qt_TexCoord0 * area.zw;
    float d = 1e6, left = 0.0;
    for (int i = 0; i < COUNT - 1; i++) {
        vec4 a = nodes[i], b = nodes[i + 1];
        vec2 ab = b.xy - a.xy;
        float k = clamp(dot(p - a.xy, ab) / max(dot(ab, ab), 1e-4), 0.0, 1.0);
        float one = length(p - a.xy - ab * k) - mix(a.z, b.z, k);
        if (one < d) {
            d = one;
            left = mix(a.w, b.w, k);
        }
    }
    float fresh = smoothstep(0.0, 1.0, left);
    // White at the dot, and the phosphor of the theme where it cools down.
    vec3 cold = mix(hue.rgb, vec3(1.0), 0.25);
    vec3 color = mix(cold, vec3(1.0), fresh * fresh);
    // The tail falls apart into the lines of a tube.
    float row = 0.5 + 0.5 * cos(p.y * 2.0944);
    float lines = mix(1.0, smoothstep(0.15, 0.75, row), (1.0 - fresh) * min(crt, 1.0));

    fragColor = vec4(0.0);
    float light = exp(-max(d, 0.0) / 3.5) * smoothstep(14.0, 6.0, d);
    over(fragColor, hue.rgb, light * 0.42 * glow * fresh);
    // A thin shade outside shows it on white.
    over(fragColor, vec3(0.0), smoothstep(2.0, 0.3, d) * smoothstep(-0.8, 0.3, d) * 0.4 * fresh);
    float inside = clamp(0.5 - d, 0.0, 1.0);
    over(fragColor, color, inside * mix(0.3, 0.46, fresh) * smoothstep(0.0, 0.3, left) * lines);
    float edge = clamp(1.15 - abs(d + 0.65), 0.0, 1.0);
    over(fragColor, color, edge * 0.9 * fresh * lines);
    float far = length(p - nodes[0].xy) - 3.0;
    over(fragColor, vec3(0.0), smoothstep(1.6, 0.0, far) * 0.3 * core);
    over(fragColor, vec3(1.0), clamp(0.5 - far, 0.0, 1.0) * core);
    fragColor *= qt_Opacity;
}
