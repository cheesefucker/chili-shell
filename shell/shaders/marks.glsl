// Marks the shell draws with: bars, hatch and characters, and the waves that run over them.
// Include it after the uniforms. Sizes are in logical pixels.

// One pixel of the screen. Distances jump between cells, so their own derivatives do not fit.
// It has to be measured before any branch.
float pixel = 1.0;

void measure() {
    pixel = max(length(vec2(dFdx(qt_TexCoord0.x), dFdy(qt_TexCoord0.x))) * size.x, 0.0001);
}

float soft(float d) {
    return clamp(0.5 - d / pixel, 0.0, 1.0);
}

float box(vec2 p, vec2 extent, float r) {
    r = min(r, min(extent.x, extent.y));
    vec2 q = abs(p) - extent + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float line(vec2 p, vec2 a, vec2 b, float w) {
    vec2 q = p - a, d = b - a;
    return length(q - d * clamp(dot(q, d) / dot(d, d), 0.0, 1.0)) - w;
}

// Characters around the middle of their cell, about 8 by 12.
float slash(vec2 p) {
    return line(p, vec2(-2.9, 5.6), vec2(2.9, -5.6), 1.05);
}

float plus(vec2 p) {
    return min(line(p, vec2(-3.2, 0.0), vec2(3.2, 0.0), 0.95), line(p, vec2(0.0, -3.2), vec2(0.0, 3.2), 0.95));
}

float star(vec2 p) {
    float d = line(p, vec2(0.0, -3.7), vec2(0.0, 3.7), 0.9);
    d = min(d, line(p, vec2(-3.2, -1.85), vec2(3.2, 1.85), 0.9));
    return min(d, line(p, vec2(-3.2, 1.85), vec2(3.2, -1.85), 0.9));
}

float hash(vec2 p) {
    float d = line(p, vec2(-1.0, -4.6), vec2(-2.2, 4.6), 0.85);
    d = min(d, line(p, vec2(2.2, -4.6), vec2(1.0, 4.6), 0.85));
    d = min(d, line(p, vec2(-3.6, -1.7), vec2(3.9, -1.7), 0.85));
    return min(d, line(p, vec2(-3.9, 1.7), vec2(3.6, 1.7), 0.85));
}

float colon(vec2 p) {
    return min(length(p - vec2(0.0, -2.8)), length(p - vec2(0.0, 2.8))) - 1.35;
}

float equals(vec2 p) {
    return min(line(p, vec2(-3.2, -1.9), vec2(3.2, -1.9), 0.95), line(p, vec2(-3.2, 1.9), vec2(3.2, 1.9), 0.95));
}

// From dense to thin, for k from 0 to 1.
float dense(vec2 p, float k) {
    return k < 0.25 ? hash(p) : k < 0.5 ? star(p) : k < 0.75 ? plus(p) : colon(p);
}

// Where the thing that is seen at p would be without the waves. The light of the wave goes
// to glow: colour and strength.
vec2 ripple(vec2 p, vec4 wave, vec4 tone, inout vec4 glow) {
    if (wave.w <= 0.0)
        return vec2(0.0);
    vec2 away = p - wave.xy;
    float far = max(length(away), 1.0);
    float q = far - wave.z * 560.0;
    if (abs(q) >= 64.0)
        return vec2(0.0);
    float c = cos(q / 64.0 * 1.5708);
    float power = c * c * wave.w * exp(-wave.z * 2.4);
    if (power > glow.a)
        glow = vec4(tone.rgb, power);
    return away / far * power * 11.0;
}

vec2 warp(vec2 p, out vec4 glow) {
    measure();
    glow = vec4(0.0);
    vec2 at = p + origin;
    vec2 shift = ripple(at, wave0, tone0, glow) + ripple(at, wave1, tone1, glow) + ripple(at, wave2, tone2, glow);
    vec2 away = at - pointer.xy;
    float far = length(away);
    if (pointer.z > 0.01 && far < 60.0) {
        float k = 1.0 - far / 60.0;
        shift += away / max(far, 1.0) * k * k * pointer.z * 7.0;
        if (k * k * 0.5 * pointer.z > glow.a)
            glow = vec4(ink.rgb, k * k * 0.5 * pointer.z);
    }
    glow.a = min(1.0, glow.a * 1.3);
    return p - shift;
}

// Puts a mark over the rest. Colours are premultiplied.
vec4 over(vec4 under, vec3 color, float alpha) {
    return under * (1.0 - alpha) + vec4(color * alpha, alpha);
}

vec3 lit(vec3 color, vec4 glow) {
    return mix(color, glow.rgb, glow.a);
}
