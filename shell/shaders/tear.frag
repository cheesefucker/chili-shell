#version 440

// What was pressed is torn in rows for a moment, and the three colours come back together.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(binding = 1) uniform sampler2D source;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    // From 0, when it is pressed, to 1.
    float age;
    float seed;
    vec2 size;
};

float random(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void main() {
    vec2 p = qt_TexCoord0 * size;
    float left = (1.0 - age) * (1.0 - age);
    // It jumps a few times, and does not slide.
    float beat = floor(age * 5.0) + seed;
    float row = floor(p.y / (random(vec2(floor(p.y / 9.0), beat)) < 0.5 ? 3.0 : 2.0));
    float far = random(vec2(row, beat)) < 0.55 ? (random(vec2(row, beat + 7.0)) - 0.5) * 22.0 * left : 0.0;
    float apart = 1.0 + 4.5 * left;
    vec2 at = p + vec2(far, 0.0);
    vec4 r = texture(source, (at + vec2(apart, 0.0)) / size);
    vec4 g = texture(source, at / size);
    vec4 b = texture(source, (at - vec2(apart, 0.0)) / size);
    fragColor = vec4(r.r, g.g, b.b, max(g.a, max(r.a, b.a))) * qt_Opacity;
}
