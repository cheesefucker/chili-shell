#version 440

// The room around the workspaces: a floor and a ceiling of thin lines that go to the horizon.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    vec2 middle;
    // How the head is turned, in radians, and how far it went to the side and back.
    vec2 turn;
    vec2 went;
    float focal;
    float time;
    float power;
    vec4 back;
    vec4 low;
    vec4 dim;
    vec4 hot;
};

float random(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

void main() {
    vec3 ray = vec3((qt_TexCoord0 * size - middle) / focal, 1.0);
    float c = cos(turn.y), s = sin(turn.y);
    ray.yz = vec2(c * ray.y + s * ray.z, -s * ray.y + c * ray.z);
    c = cos(turn.x);
    s = sin(turn.x);
    ray.xz = vec2(c * ray.x - s * ray.z, s * ray.x + c * ray.z);
    float high = ray.y / length(ray);
    float far = 1.0 / max(abs(ray.y), 0.001);
    vec2 at = vec2(ray.x, ray.z) * far * 1.6 + vec2(went.x, went.y);
    vec2 wide = fwidth(at) + 0.0005;
    vec2 near = abs(fract(at - 0.5) - 0.5);
    vec2 lines = 1.0 - smoothstep(wide * 0.5, wide * 1.6, near);
    // Lines that are closer than the dots are not drawn.
    lines *= 1.0 - smoothstep(0.15, 0.5, wide);
    float fade = exp(-far * 0.16) * smoothstep(0.0, 0.12, abs(high));
    float grid = max(lines.x, lines.y) * 0.5 + lines.x * lines.y * 1.4;
    // Something runs along some of the lines.
    float lane = floor(at.x + 0.5);
    float run = fract(at.y * 0.06 - time * (0.06 + 0.1 * random(vec2(lane, 3.0))) + random(vec2(lane, 7.0)));
    float pulse = lines.x * pow(run, 14.0) * step(0.55, random(vec2(lane, 1.0)));
    float horizon = exp(-abs(high) * 9.0);
    vec3 color = back.rgb * 0.55;
    color += mix(low.rgb, dim.rgb, 0.35) * horizon * 0.3;
    color += dim.rgb * grid * fade * 0.55;
    color += hot.rgb * pulse * fade * 1.2;
    fragColor = vec4(color, 1.0) * power * qt_Opacity;
}
