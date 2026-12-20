#version 440

// A light with rays. It only adds to what is under it.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float power;
    vec2 size;
    vec4 tone;
};

float ray(float along, float across, float reach) {
    return exp(-abs(across) * 1.1) * pow(max(0.0, 1.0 - abs(along) / reach), 3.0);
}

void main() {
    vec2 p = (qt_TexCoord0 - 0.5) * size;
    float far = length(p), reach = size.x * 0.5;
    float core = exp(-far * far / 9.0);
    float halo = exp(-far / 7.0) * 0.45;
    // Every colour goes its own way.
    vec3 streak = vec3(ray(p.x - 5.0, p.y, reach), ray(p.x, p.y, reach * 0.8), ray(p.x + 5.0, p.y, reach)) * 0.8;
    float upright = ray(p.y, p.x, size.y * 0.4) * 0.5;
    vec3 rim = exp(-pow((vec3(far) - vec3(19.0, 17.0, 15.0)) / 1.6, vec3(2.0))) * 0.12;
    float edge = clamp((size.y * 0.5 - abs(p.y)) / 8.0, 0.0, 1.0);
    vec3 light = vec3(core) + tone.rgb * (halo + upright) + streak * (0.35 + tone.rgb) + rim;
    fragColor = vec4(light * edge * power, 0.0) * qt_Opacity;
}
