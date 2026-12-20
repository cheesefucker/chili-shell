#version 440

// The colour of a thing runs out of its edges and gets soft, like ink in water. Red goes
// further than blue.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(binding = 1) uniform sampler2D source;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float seed;
    // How far it may run, how much of that it has, and how much is left of it.
    float reach;
    float spread;
    float fade;
    vec2 size;
    // This part of the picture, from 0 to 1: the corner and the size.
    vec4 place;
    // The thing on it: the middle and the half of the size.
    vec4 box;
};

float random(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f *= f * (3.0 - 2.0 * f);
    return mix(mix(random(i), random(i + vec2(1, 0)), f.x), mix(random(i + vec2(0, 1)), random(i + vec2(1, 1)), f.x), f.y);
}

vec2 swirl(vec2 p) {
    p = p / 85.0 + seed;
    return vec2(noise(p + time * 0.25), noise(p.yx + 17.0 - time * 0.2)) - 0.5;
}

void main() {
    vec2 p = qt_TexCoord0 * size;
    vec2 bend = swirl(p) + swirl(p * 2.3) * 0.5;
    vec2 away = p + bend * reach * 0.9 - box.xy;
    // The things are round rather than square.
    float round_ = min(box.z, box.w) * 0.8;
    vec2 q = abs(away) - box.zw + round_;
    float far = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - round_;
    float edge = reach * spread;
    // It starts at the edge, and does not cover the thing itself.
    float there = (1.0 - smoothstep(edge * 0.35, edge, far)) * smoothstep(-round_ * 0.75, 0.0, far) * fade;
    if (there < 0.004) {
        fragColor = vec4(0.0);
        return;
    }
    // Back to where the colour came from, by a way that is not straight.
    vec2 back = -normalize(away + 0.001) * (max(far, 0.0) + 22.0) - bend * reach * 0.35;
    float start = random(p + fract(time) * 31.0);
    vec3 sum = vec3(0.0), weight = vec3(0.0);
    for (int i = 0; i < 14; i++) {
        float t = (float(i) + start) / 14.0;
        vec2 side = vec2(-back.y, back.x) * (random(vec2(float(i), start)) - 0.5) * 0.7;
        vec3 w = vec3(0.35) + vec3(1.3, 0.8, 0.45) * t;
        for (int c = 0; c < 3; c++) {
            vec2 at = p + (back * t * 1.25 + side * t) * (1.25 - 0.25 * float(c));
            sum[c] += texture(source, place.xy + at / size * place.zw)[c] * w[c];
        }
        weight += w;
    }
    vec3 color = sum / weight;
    // Ink is stronger than what it came from.
    float grey = dot(color, vec3(0.3, 0.59, 0.11));
    color = clamp(mix(vec3(grey), color, 1.55) * 1.08, 0.0, 1.0);
    fragColor = vec4(color, 1.0) * there * 0.94 * qt_Opacity;
}
