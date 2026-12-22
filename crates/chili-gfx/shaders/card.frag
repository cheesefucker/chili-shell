#version 440

// A picture with round corners and an edge, seen from any side. Everything is in one pass, so
// that a large one that changes all the time needs no picture in between.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(binding = 1) uniform sampler2D source;
// What shows through where the picture is clear, until the background covers it.
layout(binding = 2) uniform sampler2D under;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float corner;
    // How wide the edge is, and how much of the picture is covered with the background.
    float edge_;
    float veil;
    vec2 size;
    // The part of the picture that is shown: left, top, width, height.
    vec4 crop;
    vec4 back;
    vec4 tone;
    // The part of what is under that is behind the picture, and how much the background covers it.
    vec4 below;
    float fill;
};

void main() {
    vec2 c = abs((qt_TexCoord0 - 0.5) * size) - size * 0.5 + corner;
    float away = length(max(c, 0.0)) + min(max(c.x, c.y), 0.0) - corner;
    // One dot of the screen, however far it is.
    float dot_ = max(fwidth(away), 0.001);
    vec4 picture = texture(source, crop.xy + qt_TexCoord0 * crop.zw);
    vec3 behind = mix(texture(under, below.xy + qt_TexCoord0 * below.zw).rgb, back.rgb, fill);
    vec3 color = mix(picture.rgb + behind * (1.0 - picture.a), back.rgb, veil);
    color = mix(color, tone.rgb, tone.a * clamp((away + edge_) / dot_ + 0.5, 0.0, 1.0));
    // At the desktop it has no corners, and nothing may shine through its edge.
    float there = corner < 0.5 ? 1.0 : clamp(0.5 - away / dot_, 0.0, 1.0);
    fragColor = vec4(color, 1.0) * there * qt_Opacity;
}
