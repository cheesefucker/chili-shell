#version 440

// The colour of a thing leaks out of it like out of a broken file: rows are drawn out to the
// sides, blocks get to a wrong place, and the three colours do not go equally far.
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

// Soft along the row, and every colour from its own place.
vec3 smear(vec2 at, float apart, float wide) {
    vec3 sum = vec3(0.0);
    for (int i = -2; i <= 2; i++) {
        vec2 q = at + vec2(float(i) * wide, 0.0);
        sum.r += texture(source, place.xy + (q + vec2(apart, 0.0)) / size * place.zw).r;
        sum.g += texture(source, place.xy + q / size * place.zw).g;
        sum.b += texture(source, place.xy + (q - vec2(apart, 0.0)) / size * place.zw).b;
    }
    return sum / 5.0;
}

void main() {
    vec2 p = floor(qt_TexCoord0 * size / 2.0) * 2.0;
    // It jumps, and does not flow.
    float beat = floor(time * 13.0), slow = floor(time * 4.0);
    float edge = reach * spread;
    // Rows of different heights.
    float band = floor(p.y / 42.0);
    float tall = random(vec2(band, seed)) < 0.4 ? 14.0 : random(vec2(band, seed + 4.0)) < 0.6 ? 6.0 : 2.0;
    float row = floor(p.y / tall) * tall;
    float chance = random(vec2(row, seed)), now = random(vec2(row, beat + seed));
    vec2 away = vec2(p.x, row) - box.xy;
    vec2 out_ = max(abs(away) - box.zw, 0.0);
    float way = away.x < 0.0 ? -1.0 : 1.0;
    vec3 color = vec3(0.0);
    float there = 0.0;

    // Rows that are drawn out. The ones above and below the thing are shorter and fewer.
    float beside = 1.0 - out_.y / max(edge * 0.5, 1.0);
    float length_ = edge * 1.45 * chance * chance * (0.8 + 0.4 * now) * beside;
    // Some start inside of the thing.
    float start = box.z * (1.0 - 0.45 * random(vec2(row, seed + 9.0)));
    float far = abs(away.x) - start;
    if (beside > 0.0 && chance < 0.97 && far > 0.0 && far < length_ + box.z - start && now < 0.35 + 0.65 * fade) {
        float along = far / max(length_ + box.z - start, 1.0);
        // The end crumbles.
        float crumb = random(vec2(floor(p.x / 10.0), row + beat));
        if (crumb > (along - 0.45) * 1.8 && crumb > 1.0 - fade * 1.6) {
            float from = box.x + way * (start - far * 0.16 - 6.0);
            color = smear(vec2(from, clamp(row + tall * 0.5, box.y - box.w, box.y + box.w)), 5.0 + 22.0 * along, 2.0 + 7.0 * along);
            there = 1.0;
        }
    }
    // Blocks of the thing that were written to a wrong place.
    vec2 grid = random(vec2(floor(p.y / 48.0), seed + slow)) < 0.5 ? vec2(48.0, 12.0) : vec2(20.0, 20.0);
    vec2 cell = floor(p / grid);
    vec2 off = abs((cell + 0.5) * grid - box.xy) - box.zw;
    float distance_ = length(max(off, 0.0));
    float lost = random(cell + vec2(seed, slow * 3.0));
    if (distance_ < edge * 0.9 && lost > 1.0 - 0.17 * fade * (1.0 - distance_ / max(edge, 1.0))) {
        vec2 jump = (vec2(random(cell + 5.0 + slow), random(cell + 11.0 + slow)) - 0.5) * box.zw * 1.6;
        color = smear(box.xy + jump + fract(p / grid) * grid, 9.0, 1.0);
        there = 1.0;
    }
    if (there < 0.5) {
        fragColor = vec4(0.0);
        return;
    }
    // Stronger than what it came from.
    float grey = dot(color, vec3(0.3, 0.59, 0.11));
    color = clamp(mix(vec3(grey), color, 1.7) * 1.12, 0.0, 1.0);
    fragColor = vec4(color, 1.0) * qt_Opacity;
}
