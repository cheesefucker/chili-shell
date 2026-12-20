#version 440

// The room around the workspaces: a quiet dark, a little lighter at the horizon, which turns
// with the head. Nothing in it moves by itself.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    vec2 middle;
    // How the head is turned, in radians.
    vec2 turn;
    float focal;
    float power;
    vec4 back;
    vec4 low;
    vec4 dim;
};

float random(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

void main() {
    vec3 ray = vec3((qt_TexCoord0 * size - middle) / focal, 1.0);
    float c = cos(turn.y), s = sin(turn.y);
    ray.yz = vec2(c * ray.y + s * ray.z, -s * ray.y + c * ray.z);
    float high = ray.y / length(ray);
    float horizon = exp(-abs(high) * 5.0);
    vec3 color = back.rgb * 0.55;
    color += mix(low.rgb, dim.rgb, 0.35) * horizon * 0.22;
    // The floor is a little lighter than the sky.
    color += low.rgb * 0.06 * smoothstep(0.0, 0.7, high);
    // A grain that stays, against stairs in the dark gradient.
    color += (random(floor(qt_TexCoord0 * size)) - 0.5) / 255.0;
    fragColor = vec4(color, 1.0) * power * qt_Opacity;
}
