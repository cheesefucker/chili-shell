#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    vec2 look;
    float time;
    float beat;
    float hop;
    float grown;
};

#include "dots.glsl"

// The wallpaper: a pepper with wings and a halo, in a room of wires above the clouds.
float clouds(vec2 p) {
    return noise(p) * 0.5 + noise(p * 2.1 + 3.0) * 0.27 + noise(p * 4.3 + 7.0) * 0.15 + noise(p * 8.7) * 0.08;
}

mat2 turn(float a) {
    float c = cos(a), s = sin(a);
    return mat2(c, -s, s, c);
}

float pod(vec3 p) {
    float y = p.y, k = clamp((y + 0.62) / 1.05, 0.0, 1.0);
    p.x -= 0.36 * (1.0 - k) * (1.0 - k) - 0.1 * sin(k * 3.1);
    float r = 0.165 * pow(k, 0.66) * (1.0 - 0.3 * smoothstep(0.8, 1.0, k));
    float d = length(p.xz) - r - 0.012 * sin(atan(p.z, p.x) * 3.0) * k;
    return max(d, abs(y + 0.1) - 0.53) * 0.62;
}

float stem(vec3 p) {
    p.y -= 0.405;
    float cap = length(p * vec3(1.0, 1.9, 1.0) - vec3(0.0, -0.01, 0.0)) - 0.112 - 0.012 * cos(atan(p.z, p.x) * 5.0);
    p.x -= p.y * p.y * 2.2;
    return min(max(length(p.xz) - 0.021 - 0.05 * p.y, abs(p.y - 0.1) - 0.1), cap) * 0.55;
}

float pepper(vec3 p) {
    return min(pod(p), stem(p));
}

vec3 room(vec2 p, vec2 uv, vec2 m, float b) {
    vec3 eye = vec3(m.x * 3.0 + hop, -m.y * 2.0, 0.0), ray = normalize(vec3(uv, 0.85));
    vec3 wall = (sign(ray) * vec3(1.5, 0.86, 0.0) - eye) / ray;
    bool side = wall.x < wall.y;
    float d = min(wall.x, wall.y);
    vec3 at = eye + ray * d;
    if (at.z >= 4.2) {
        float star = step(0.994, random(p));
        return shade(star * (0.4 + 0.6 * sin(time * 2.0 + random(p + 3.0) * 40.0)), b);
    }
    vec2 g = side ? at.zy + vec2(time * 0.12, 0.0) : at.xz + vec2(0.0, time * 0.12);
    vec2 c = abs(fract(g / 0.29 + 0.5) - 0.5) * 0.29;
    return shade(step(min(c.x, c.y), 0.0012 + d * 0.0026) * (0.72 - 0.1 * d), b * 0.6 + 0.2);
}

void main() {
    vec2 p = here(), a = area();
    vec2 uv = vec2(p.x - a.x * 0.5, a.y * 0.5 - p.y) / a.y;
    float b = bayer(p);
    vec2 m = look * 0.05;
    vec3 color = room(p, uv, m, b);

    vec2 q = uv * vec2(2.1, 2.6) + vec2(time * 0.016 - m.x, 0.0);
    float f = clouds(q), density = f + abs(uv.x) * 0.5 - uv.y * 1.15 - 1.06;
    if (density > 0.0) {
        float light = clamp((f - clouds(q + vec2(-0.12, 0.16))) * 3.2 + 0.3 + density * 0.18, 0.0, 0.86);
        color = shade(light * smoothstep(0.0, 0.05, density), b);
    }

    // It gets smaller on tall screens.
    float fit = 1.16 * max(1.0, a.y / a.x * 1.05);
    vec2 c = (uv - vec2(0.008 + m.x * 0.5, m.y * 0.5 + sin(time * 0.9) * 0.008)) * fit;

    vec2 h = c - vec2(0.0, 0.2);
    float r = length(h), k = atan(h.y, h.x) / 6.28318 * 44.0, ray = floor(k + 0.5), off = abs(k - ray) * 6.28318 / 44.0 * r;
    float reach = (0.2 + 0.012 * mod(ray, 2.0) + 0.03 * beat + 0.006 * sin(ray * 2.0 + time * 3.0)) * grown;
    if (r > 0.125 && r < reach && off < 0.0028)
        color = ink.rgb;
    if (abs(r - reach) < 0.006 && off < 0.0055)
        color = mod(ray, 2.0) < 0.5 ? fill.rgb : ink.rgb;

    vec2 w = vec2(abs(c.x), c.y) - vec2(0.035, 0.06);
    float far = length(w), along = (atan(w.y, w.x) - sin(time * 0.9) * 0.05 - beat * 0.03 + 1.25) / 2.15;
    if (along > 0.0 && along < 1.0 && far > 0.03) {
        float i = floor(along * 30.0), part = fract(along * 30.0);
        float reach = (0.2 + 0.3 * smoothstep(0.0, 0.9, along)) * (0.82 + 0.18 * random(vec2(i, 2.0))) * grown * (1.0 - 0.25 * smoothstep(0.93, 1.0, along));
        float e = 1.0 - far / reach;
        float light = (0.35 + 0.65 * random(vec2(i, floor(far * 70.0)))) * (0.35 + e * 1.2) * (1.0 - pow(abs(part - 0.5) * 2.0, 3.0) * 0.85) * (0.75 + 0.35 * fract(far * 9.0 - i * 0.37)) + 0.18 * beat;
        if (e > 0.0 && random(p + floor(time * 6.0) * step(0.93, random(p))) > 0.12)
            color = shade(light, b);
    }

    if (abs(c.x) < 0.26 && abs(c.y) < 0.36 && grown > 0.05) {
        vec3 eye = vec3(0.0, 0.0, -2.0), to = normalize(vec3(c * 2.05 / grown, 2.0)), at = eye;
        mat2 spin = turn(sin(time * 0.5) * 1.1 + look.x * 0.7);
        float z = 1.4, d = 1.0;
        for (int i = 0; i < 44 && d > 0.003 && z < 2.8; i++) {
            at = eye + to * z;
            at.xz *= spin;
            d = pepper(at);
            z += d;
        }
        if (d <= 0.003) {
            vec2 s = vec2(0.004, 0.0);
            vec3 normal = normalize(vec3(pepper(at + s.xyy), pepper(at + s.yxy), pepper(at + s.yyx)) - d);
            vec3 lamp = vec3(-0.5, 0.6, -0.65), back_ = -to;
            lamp.xz *= spin;
            back_.xz *= spin;
            lamp = normalize(lamp);
            float light = 0.12 + max(dot(normal, lamp), 0.0) * 0.72 + pow(max(dot(normal, normalize(lamp + back_)), 0.0), 60.0) + pow(1.0 - max(dot(normal, back_), 0.0), 3.0) * 0.35 + beat * 0.12;
            if (stem(at) < pod(at))
                color = shade(light * 0.9, b);
            else
                color = light > 0.95 ? ink.rgb : light * 1.15 > b ? (light < 0.45 ? hot.rgb : fill.rgb) : back.rgb;
        }
    }
    fragColor = vec4(color, 1.0) * qt_Opacity;
}
