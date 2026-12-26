#version 440

// The hands go to another computer or come from there: a wave at the place where the pointer was or
// is, and a line along the edge that is there as long as they are.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float glow;
    float crt;
    // How far the wave has come, from 0 to 1.
    float t;
    // The size, the place of the gate along the edge, and the edge: left, right, top, bottom.
    vec4 area;
    vec4 hue;
    // 0 for the wave and 1 for the line, 1 for a wave that goes out and -1 for one that falls in,
    // how much of the line is there, and how bright it is.
    vec4 how;
};

float rows(float y) {
    float row = 0.5 + 0.5 * cos(y * 2.0944);
    return mix(1.0, smoothstep(0.1, 0.7, row), min(crt, 1.0) * 0.6);
}

vec4 wave(vec2 p) {
    float r = length(p), far = area.x * 0.5 - 24.0;
    bool goes = how.y > 0.0;
    float way = goes ? 1.0 - pow(1.0 - t, 3.0) : 1.0 - t * t * t;
    float fade = goes ? (1.0 - t) * (1.0 - t * 0.3) : smoothstep(0.0, 0.2, t) * (1.0 - smoothstep(0.94, 1.0, t));
    float light = 0.0;
    for (int i = 0; i < 3; i++) {
        float radius = max(far * way * (1.0 - 0.24 * float(i)), 2.0);
        float one = r - radius;
        // Sharp in front and soft behind.
        float soft = (one > 0.0) == goes ? 2.0 : 9.0 + 14.0 * way;
        light += exp(-abs(one) / soft) * (1.0 - 0.32 * float(i));
    }
    float core = exp(-r * r / 160.0) * (goes ? pow(1.0 - t, 2.0) : smoothstep(0.55, 0.92, t));
    float ring = light * fade * 0.75;
    float a = clamp(ring * rows(p.y) + core, 0.0, 1.0) * smoothstep(area.x * 0.5, far, r);
    vec3 color = mix(hue.rgb, vec3(1.0), clamp(core + ring * 0.25, 0.0, 1.0));
    return vec4(color, 1.0) * a;
}

vec4 line(vec2 p) {
    bool side = area.w < 1.5;
    float d = area.w < 0.5 ? p.x : area.w < 1.5 ? area.x - p.x : area.w < 2.5 ? p.y : area.y - p.y;
    float s = side ? p.y : p.x, whole = side ? area.y : area.x;
    float off = abs(s - area.z), front = how.z * (max(area.z, whole - area.z) + 60.0);
    float there = smoothstep(front, front - 60.0, off);
    float near = exp(-off / 160.0);
    float light = (clamp(2.5 - d, 0.0, 1.0) * 0.85 + exp(-d / 5.0) * 0.5 * (0.4 + glow)) * mix(0.45, 1.0, near) * there;
    // The front runs ahead as a spark.
    float spark = exp(-abs(off - front) / 16.0) * exp(-d / 6.0) * step(how.z, 0.999) * step(0.001, how.z);
    float thick = side ? area.x : area.y;
    float a = clamp(light + spark, 0.0, 1.0) * how.w * smoothstep(thick, thick * 0.6, d);
    return vec4(mix(hue.rgb, vec3(1.0), clamp(spark + near * 0.35, 0.0, 1.0)), 1.0) * a;
}

void main() {
    vec2 p = qt_TexCoord0 * area.xy;
    fragColor = (how.x < 0.5 ? wave(p - area.xy * 0.5) : line(p)) * qt_Opacity;
}
