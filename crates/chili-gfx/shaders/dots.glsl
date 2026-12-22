// What the pictures are made of. Coordinates are whole dots, from the top left corner.
// Include it after the uniforms.

vec2 here() {
    return floor(qt_TexCoord0 * size / dot_);
}

vec2 area() {
    return floor(size / dot_ + 0.5);
}

float bayer2(vec2 a) {
    a = floor(a);
    return fract(a.x / 2.0 + a.y * a.y * 0.75);
}

float bayer(vec2 a) {
    return bayer2(a * 0.5) * 0.25 + bayer2(a);
}

// Covers that share of the dots.
bool dither(vec2 p, float level) {
    return bayer(p) + 0.03 < level;
}

bool inside(vec2 p, vec2 from, vec2 to) {
    return p.x >= from.x && p.y >= from.y && p.x < to.x && p.y < to.y;
}

float random(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f *= f * (3.0 - 2.0 * f);
    return mix(mix(random(i), random(i + vec2(1, 0)), f.x), mix(random(i + vec2(0, 1)), random(i + vec2(1, 1)), f.x), f.y);
}

// The colour for a brightness from 0 to 1.
vec3 shade(float level, float b) {
    float w = clamp(level, 0.0, 1.0) * 3.0;
    float q = floor(w) + step(b + 0.03, fract(w));
    return q < 0.5 ? back.rgb : q < 1.5 ? low.rgb : q < 2.5 ? dim.rgb : ink.rgb;
}
