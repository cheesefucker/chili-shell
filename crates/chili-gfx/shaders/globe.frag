#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"
// Red is the land, green the lights of the cities, blue the ice.
layout(binding = 1) uniform sampler2D earth;

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    // The point in the middle, in radians to the north and to the east.
    float north;
    float east;
    // Of the globe and of the lower corners, in dots.
    float radius;
    float corner;
    float unused;
    // Where the sun stands above, as the point in the middle.
    vec2 sun;
};

#include "dots.glsl"

const float PI = 3.14159265;

vec3 point(float up, float right) {
    return vec3(cos(up) * sin(right), sin(up), cos(up) * cos(right));
}

float clouds(vec2 at) {
    // They are the same where the map ends and begins.
    vec2 q = vec2(cos(at.y), sin(at.y)) * 3.0 * cos(at.x);
    vec2 r = q + vec2(at.x * 5.0, time * 0.012);
    return noise(r) * 0.55 + noise(r * 2.3 + 11.0) * 0.30 + noise(r * 5.1 + 3.0) * 0.15;
}

// The Earth in the colours it has, with its day and its night.
void main() {
    vec2 p = here(), a = area();
    float b = bayer(p);
    vec2 q = (p + 0.5 - a * 0.5) / radius;
    q.y = -q.y;
    float far = length(q);
    vec3 light = point(sun.x, sun.y - east);
    // As it is seen: the point in the middle comes to the front.
    vec3 lit = vec3(light.x, light.y * cos(north) - light.z * sin(north), light.z * cos(north) + light.y * sin(north));

    vec3 color = mix(vec3(0.015, 0.012, 0.07), vec3(0.09, 0.04, 0.20), floor(p.y / a.y * 6.0 + b) / 6.0);
    vec2 cell = floor(p / 10.0);
    float star = random(cell);
    if (star > 0.5 && p == cell * 10.0 + floor(vec2(random(cell + 3.0), random(cell + 8.0)) * 10.0))
        color = mix(color, mix(vec3(0.7, 0.85, 1.0), vec3(1.0, 0.85, 0.7), fract(star * 7.0)), 0.55 + 0.45 * sin(time * (0.8 + star) + star * 50.0));

    if (far >= 1.0) {
        float side = 0.25 + 0.75 * smoothstep(-0.5, 0.6, dot(vec3(q / far, 0.0), lit));
        float air = exp(-(far - 1.0) * 13.0) * side;
        color += vec3(0.10, 0.45, 1.0) * floor(air * 5.0 + b) / 5.0;
    } else {
        vec3 v = vec3(q, sqrt(1.0 - far * far));
        vec3 e = vec3(v.x, v.y * cos(north) + v.z * sin(north), v.z * cos(north) - v.y * sin(north));
        float up = asin(clamp(e.y, -1.0, 1.0)), right = east + atan(e.x, e.z);
        vec3 map = textureLod(earth, vec2(fract(right / (2.0 * PI) + 0.5), 0.5 - up / PI), 0.0).rgb;
        float height = noise(vec2(right * 9.0, up * 11.0)) * 0.6 + noise(vec2(right * 23.0, up * 27.0)) * 0.4;
        float lat = abs(up) * 180.0 / PI;

        vec3 sea = mix(vec3(0.02, 0.16, 0.58), vec3(0.06, 0.48, 0.92), floor(v.z * 4.0 + b) / 4.0);
        vec3 land = mix(vec3(0.10, 0.58, 0.22), vec3(0.42, 0.85, 0.30), step(b, height));
        float dry = smoothstep(12.0, 20.0, lat) * (1.0 - smoothstep(30.0, 38.0, lat)) * smoothstep(0.35, 0.55, height + 0.12);
        land = mix(land, vec3(0.96, 0.76, 0.36), step(b + 0.02, dry));
        land = mix(land, vec3(0.62, 0.72, 0.62), step(b + 0.02, smoothstep(56.0, 74.0, lat)));
        land = mix(land, vec3(0.93, 0.98, 1.0), step(0.5, map.b));
        vec3 ground = map.r > 0.5 ? land : map.r > 0.2 ? vec3(0.25, 0.80, 0.90) : sea;
        // The ice of the north is no land.
        if (map.r < 0.5 && up > 0.0 && lat > 80.0 + 4.0 * height)
            ground = vec3(0.88, 0.95, 1.0);

        float day = dot(v, lit);
        if (map.r <= 0.2) {
            float shine = pow(max(0.0, dot(reflect(-lit, v), vec3(0.0, 0.0, 1.0))), 14.0);
            ground += vec3(1.0, 0.9, 0.6) * floor(shine * 4.0 + b) / 4.0 * 0.6;
        }
        float mass = clouds(vec2(up, right + time * 0.004));
        ground = mix(ground, vec3(1.0), mass > 0.68 ? 0.85 : mass > 0.63 && b < 0.5 ? 0.6 : 0.0);

        float sunlight = clamp(floor(smoothstep(-0.14, 0.30, day) * 5.0 + b) / 5.0, 0.0, 1.0);
        vec3 dark = ground * vec3(0.10, 0.11, 0.26) + vec3(0.01, 0.01, 0.05);
        dark += vec3(1.0, 0.74, 0.28) * smoothstep(0.10, 0.45, map.g) * (0.85 + 0.15 * sin(time * 3.0 + right * 90.0));
        color = mix(dark, ground, sunlight);
        // The evening is red.
        color += vec3(0.45, 0.14, 0.02) * (1.0 - smoothstep(0.0, 0.13, abs(day + 0.02))) * step(b, 0.7);
        float rim = pow(1.0 - v.z, 2.5) * (0.2 + 0.8 * smoothstep(-0.3, 0.4, day));
        color = mix(color, vec3(0.35, 0.75, 1.0), 0.75 * floor(rim * 5.0 + b) / 5.0);
    }
    color *= mod(p.y, 2.0) < 1.0 ? 1.08 : 0.84;
    vec2 out_ = max(abs(p + 0.5 - a * 0.5) - a * 0.5 + corner, 0.0);
    float inside_ = p.y > a.y * 0.5 && length(out_) > corner ? 0.0 : 1.0;
    fragColor = vec4(clamp(color, 0.0, 1.0), 1.0) * inside_ * qt_Opacity;
}
