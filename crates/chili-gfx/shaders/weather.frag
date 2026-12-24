#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    // 1 has the whole sky behind it, 0 is only an icon.
    float scene;
    float night;
    // 0 is a clear sky, 0.5 has the sun beside a cloud, 1 hides it.
    float cloud;
    float rain;
    float snow;
    float storm;
    float fog;
};

#include "dots.glsl"

// The weather in the colours it has, on an old screen. The colours are not those of the theme.
const float ICON = 30.0;

vec4 over(vec4 below, vec3 color, float a) {
    return vec4(mix(below.rgb, color, a), a + below.a * (1.0 - a));
}

float puff(vec2 q) {
    float d = min(length(q - vec2(-6.0, 1.5)) - 4.6, length(q - vec2(0.0, -2.0)) - 6.6);
    d = min(d, length(q - vec2(7.0, 1.0)) - 5.2);
    vec2 base = abs(q - vec2(0.4, 3.4)) - vec2(6.6, 2.8);
    return min(d, max(base.x, base.y));
}

float stroke(vec2 q, vec2 from, vec2 to) {
    vec2 way = to - from;
    return length(q - from - way * clamp(dot(q - from, way) / dot(way, way), 0.0, 1.0));
}

// It flashes seldom, and fades.
float flash() {
    float beat = time * 2.5;
    return storm * step(0.93, random(vec2(floor(beat), 3.0))) * (1.0 - fract(beat));
}

// Drops in columns that lean; `gap` and `run` are dots between them.
float drops(vec2 p, float gap, float run, float len, float speed) {
    float x = p.x + p.y * 0.3, column = floor(x / gap), r = random(vec2(column, 7.0));
    float at = fract(p.y / run - time * speed * (0.75 + 0.5 * r) + r * 9.0);
    return step(mod(x, gap), 1.0) * step(1.0 - len, at) * (0.45 + 0.55 * (at - 1.0 + len) / len);
}

float flakes(vec2 p, float gap, float run, float wide, float speed) {
    float seen = 0.0;
    for (float i = -1.0; i <= 1.0; i++) {
        float column = floor(p.x / gap) + i, r = random(vec2(column, 5.0));
        float x = (column + 0.5 + 0.35 * sin(time * 1.2 + r * 6.3 + p.y * 0.08)) * gap;
        float y = (fract(p.y / run - time * speed * (0.6 + 0.8 * r) + r * 7.0) - 0.5) * run;
        seen = max(seen, step(length(vec2(p.x - x, y)), wide));
    }
    return seen;
}

// What stands in the sky, about its middle.
vec4 thing(vec2 q, float b) {
    vec4 result = vec4(0.0);
    float wet = max(max(rain, snow), storm);
    vec2 sun = q - (cloud > 0.0 ? vec2(5.0, -5.0) : vec2(0.0));
    if (cloud < 0.9) {
        float far = length(sun);
        if (night < 0.5) {
            float turn = atan(sun.y, sun.x) + time * 0.35;
            float halo = 0.55 * (1.0 - smoothstep(6.0, 14.0, far));
            if (b < halo)
                result = over(result, vec3(1.0, 0.50, 0.10), 0.55);
            float reach = 11.2 + 1.3 * sin(time * 2.0 + floor((turn + 0.3927) / 0.7854) * 2.4);
            if (far > 8.0 && far < reach && abs(mod(turn + 0.3927, 0.7854) - 0.3927) * far < 1.25)
                result = over(result, vec3(1.0, 0.72, 0.12), 1.0);
            if (far < 6.6)
                result = over(result, mix(vec3(1.0, 0.95, 0.45), vec3(1.0, 0.55, 0.08), smoothstep(2.0, 6.6, far + sun.y * 0.35 + b)), 1.0);
        } else {
            float bite = length(sun - vec2(4.2, -3.0)) - 6.6;
            if (b < 0.4 * (1.0 - smoothstep(7.0, 13.0, far)))
                result = over(result, vec3(0.45, 0.50, 1.0), 0.45);
            if (far < 8.0 && bite > 0.0)
                result = over(result, mix(vec3(1.0, 0.97, 0.72), vec3(0.95, 0.72, 0.42), smoothstep(-6.0, 8.0, sun.y - sun.x * 0.4 + b * 3.0)), 1.0);
        }
    }
    vec2 bob = vec2(sin(time * 0.5) * 0.9, 0.0);
    vec2 at = q - bob - (wet > 0.0 ? vec2(0.0, -4.5) : cloud < 0.9 ? vec2(-2.0, 3.5) : vec2(-1.0, 1.0));
    // The rain comes out from under the cloud.
    vec2 fall = floor(q * 1.2);
    bool under = q.y > 0.0 && q.y < 14.0 && abs(q.x + q.y * 0.3) < 10.0;
    if (under && rain > 0.0) {
        float drop = drops(fall, rain > 0.7 ? 3.0 : 5.0, 9.0, 0.5, 1.5);
        result = over(result, mix(vec3(0.15, 0.62, 1.0), vec3(0.55, 1.0, 1.0), drop), step(0.01, drop));
    }
    if (under && snow > 0.0)
        result = over(result, vec3(0.85, 0.96, 1.0), flakes(q, 5.0, 8.0, 1.25, 0.35));
    if (cloud > 0.0 && fog < 0.5) {
        vec3 light = mix(vec3(1.0), vec3(0.62, 0.60, 0.86), max(storm, night * 0.5));
        vec3 dark = mix(vec3(0.42, 0.62, 0.95), vec3(0.28, 0.22, 0.55), max(storm, night * 0.6));
        if (cloud > 0.9) {
            vec2 back = (at - vec2(5.5, -4.0) + bob * 2.2) * 1.35;
            if (puff(back) < 0.0)
                result = over(result, mix(light, dark, 0.65 + 0.35 * step(b * 6.0, back.y + 3.0)), 1.0);
        }
        if (puff(at) < 0.0) {
            float deep = clamp((at.y + 6.5) / 13.0, 0.0, 1.0);
            result = over(result, mix(light, dark, floor(deep * 3.0 + b) / 3.0) + flash() * 0.5, 1.0);
        }
    }
    if (storm > 0.0) {
        float bolt = min(stroke(q, vec2(2.0, 1.5), vec2(-2.5, 7.0)), min(stroke(q, vec2(-2.5, 7.0), vec2(1.8, 7.4)), stroke(q, vec2(1.8, 7.4), vec2(-2.4, 13.8))));
        if (bolt < 1.2)
            result = over(result, mix(vec3(1.0, 0.78, 0.10), vec3(1.0, 1.0, 0.85), flash()), 1.0);
    }
    if (fog > 0.0) {
        float row = floor((q.y + 11.0) / 4.4);
        float shift = sin(time * 0.7 + row * 1.9) * 2.5;
        float long_ = 8.0 + 4.0 * random(vec2(row, 2.0));
        if (row >= 0.0 && row < 5.0 && mod(q.y + 11.0, 4.4) < 2.3 && abs(q.x - shift) < long_)
            result = over(result, mix(vec3(0.62, 0.78, 0.98), vec3(0.88, 0.82, 1.0), row / 4.0), 1.0);
    }
    return result;
}

vec3 sky(vec2 p, vec2 a, vec2 q, float b) {
    float deep = floor(p.y / a.y * 7.0 + b) / 7.0;
    float grey = max(max(smoothstep(0.6, 1.0, cloud), fog), max(rain, snow) * 0.8);
    vec3 top = mix(vec3(0.05, 0.25, 0.75), vec3(0.16, 0.24, 0.42), grey);
    vec3 low_ = mix(vec3(0.20, 0.68, 0.98), vec3(0.36, 0.48, 0.68), grey);
    top = mix(top, mix(vec3(0.03, 0.02, 0.16), vec3(0.06, 0.06, 0.16), grey), night);
    low_ = mix(low_, mix(vec3(0.24, 0.10, 0.46), vec3(0.16, 0.17, 0.34), grey), night);
    top = mix(top, vec3(0.06, 0.03, 0.18), storm);
    low_ = mix(low_, vec3(0.30, 0.14, 0.46), storm);
    vec3 color = mix(top, low_, deep);
    if (night > 0.5 && cloud < 0.9) {
        vec2 cell = floor(p / 9.0);
        float r = random(cell);
        if (r > 0.45 && p == cell * 9.0 + floor(vec2(random(cell + 3.0), random(cell + 8.0)) * 9.0))
            color = mix(color, mix(vec3(0.7, 0.85, 1.0), vec3(1.0, 0.9, 0.7), r), 0.55 + 0.45 * sin(time * (1.0 + r * 2.0) + r * 40.0));
    }
    if (cloud < 0.9 && b < 0.75 * exp(-length(q) / 15.0))
        color = mix(color, night > 0.5 ? vec3(0.45, 0.35, 0.95) : vec3(1.0, 0.75, 0.35), 0.35);
    // Far clouds go by.
    vec2 far = vec2(p.x * 0.04 - time * 0.10, p.y * 0.10);
    float mass = noise(far) * 0.65 + noise(far * 2.3 + 9.0) * 0.35 - p.y / a.y * 0.25;
    float cover = mass - 0.62 + 0.30 * cloud;
    if (cloud > 0.0 && cover > 0.0)
        color = mix(color, mix(vec3(0.75, 0.85, 1.0), vec3(0.32, 0.28, 0.55), max(night, storm)), cover > 0.12 - b * 0.12 ? 0.42 : 0.24);
    color += flash() * vec3(0.30, 0.28, 0.42);
    if (rain > 0.0) {
        float back = drops(p, 7.0, 26.0, 0.22, 1.6), front = drops(p + 40.0, rain > 0.7 ? 9.0 : 15.0, 38.0, 0.26, 2.1);
        color = mix(color, vec3(0.30, 0.62, 1.0), back * 0.55);
        color = mix(color, vec3(0.55, 0.95, 1.0), front * 0.9);
    }
    if (snow > 0.0) {
        color = mix(color, vec3(0.70, 0.82, 1.0), 0.6 * flakes(p + 30.0, 11.0, 24.0, 0.8, 0.16));
        color = mix(color, vec3(1.0), 0.95 * flakes(p, 17.0, 34.0, 1.5, 0.20));
    }
    if (fog > 0.0) {
        float band = noise(vec2(p.x * 0.025 + time * 0.15, p.y * 0.14)) * 0.6 + noise(vec2(p.x * 0.05 - time * 0.2, p.y * 0.25)) * 0.4;
        color = mix(color, vec3(0.75, 0.80, 0.95), 0.6 * floor(band * 4.0 + b) / 4.0);
    }
    // The temperature stands at the left, and has to be read over the clouds.
    return color * mix(0.5, 1.0, smoothstep(0.1, 0.6, p.x / a.x));
}

void main() {
    vec2 p = here(), a = area();
    float one = a.y / (scene > 0.5 ? 36.0 : ICON), b = bayer(p);
    vec2 middle = scene > 0.5 ? vec2(a.x - 27.0 * one, a.y * 0.5) : a * 0.5;
    vec2 q = (p + 0.5 - middle) / one;
    // The three rays of the tube miss each other a little.
    vec2 miss = vec2(scene > 0.5 ? 0.55 : 0.4, 0.0);
    vec4 red = thing(q - miss, b), green = thing(q, b), blue = thing(q + miss, b);
    vec3 there = vec3(red.a, green.a, blue.a), light = vec3(red.r, green.g, blue.b);
    float solid = max(there.r, max(there.g, there.b));
    vec4 result;
    if (scene > 0.5)
        result = vec4(mix(sky(p, a, q, b), light, there), 1.0);
    else
        result = vec4(light * there, solid);
    result.rgb *= mod(p.y, 2.0) < 1.0 ? 1.08 : 0.84;
    result.rgb = min(result.rgb, vec3(result.a));
    fragColor = result * qt_Opacity;
}
