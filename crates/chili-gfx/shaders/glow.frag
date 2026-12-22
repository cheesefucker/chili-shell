#version 440

// The light around what shines on a panel, in a small picture. The streams that bend its
// colours are in the alpha. See tube.frag.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(binding = 1) uniform sampler2D source;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    vec2 size;
};

float rich(vec3 c) {
    float high = max(c.r, max(c.g, c.b));
    return (high - min(c.r, min(c.g, c.b))) / max(high, 0.05) * smoothstep(0.25, 0.7, high);
}

// What shines: colours a lot, white a little.
vec3 shine(vec2 at) {
    vec3 c = texture(source, at).rgb;
    return c * (0.08 + rich(c));
}

vec3 turn(vec3 c, float angle) {
    const vec3 k = vec3(0.57735);
    return c * cos(angle) + cross(k, c) * sin(angle) + k * dot(k, c) * (1.0 - cos(angle));
}

// Slow streams that bend each other.
float flow(vec2 p) {
    vec2 q = p * 0.011;
    for (int i = 0; i < 4; i++)
        q += vec2(sin(q.y * 1.6 + time * 0.31 + float(i)), cos(q.x * 1.4 - time * 0.23 + float(i) * 2.0)) * 0.8;
    return sin(q.x + q.y);
}

void main() {
    vec2 at = qt_TexCoord0;
    float stream = flow(at * size);
    vec3 light = vec3(0.0);
    for (int i = 0; i < 8; i++) {
        float angle = float(i) * 0.7854 + 0.4;
        vec2 d = vec2(cos(angle), sin(angle)) / size;
        light += shine(at + d * 5.0) * 0.06 + shine(at + d * 14.0) * 0.045 + shine(at + d * 27.0) * 0.02;
    }
    // Flares are drawn out to the sides, and their colours fall apart.
    for (int i = 1; i <= 9; i++) {
        float far = float(i * i) * 1.1 + float(i) * 2.0;
        float fall = exp(-float(i) * 0.3) * 0.11;
        light += (shine(at + vec2(far, 0.0) / size) * vec3(0.5, 0.8, 1.4) + shine(at - vec2(far, 0.0) / size) * vec3(1.4, 0.6, 1.1)) * fall;
    }
    fragColor = vec4(max(turn(light, stream * 0.9), 0.0) * 0.5, stream * 0.5 + 0.5);
}
