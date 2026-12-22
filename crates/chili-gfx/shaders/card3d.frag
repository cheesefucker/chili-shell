#version 440

// A card on a plane seen in perspective: each dot of the screen is taken back onto the card
// through the inverse of its homography, so the picture, the corners and the edge stay sharp.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(binding = 1) uniform sampler2D source;
// The wallpaper so small that drawn large it is soft: clear windows show it behind them.
layout(binding = 2) uniform sampler2D under;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float corner;
    // How wide the edge is.
    float edge_;
    // How much the picture is covered with the background.
    float veil;
    // Where this effect lies on the screen.
    vec4 area;
    // The rows of the homography from the screen to the card.
    vec4 h0;
    vec4 h1;
    vec4 h2;
    vec2 size;
    // 1 when there is a picture.
    float textured;
    // The part of the picture that is shown: left, top, width, height.
    vec4 crop;
    vec4 back;
    vec4 tone;
    // The part of the soft wallpaper behind the card, and how much the background covers it.
    vec4 below;
    float fill;
};

void main() {
    vec3 p = vec3(area.xy + qt_TexCoord0 * area.zw, 1.0);
    vec3 q = vec3(dot(h0.xyz, p), dot(h1.xyz, p), dot(h2.xyz, p));
    if (q.z <= 0.0) {
        discard;
    }
    vec2 t = q.xy / q.z;
    vec2 c = abs(t - size * 0.5) - size * 0.5 + corner;
    float away = length(max(c, 0.0)) + min(max(c.x, c.y), 0.0) - corner;
    float dot_ = max(fwidth(away), 0.001);
    float there = clamp(0.5 - away / dot_, 0.0, 1.0);
    if (there <= 0.0) {
        discard;
    }
    vec4 picture = textured > 0.5 ? texture(source, crop.xy + t / size * crop.zw) : vec4(0.0);
    vec3 behind = mix(texture(under, below.xy + t / size * below.zw).rgb, back.rgb, fill);
    vec3 color = mix(picture.rgb + behind * (1.0 - picture.a), back.rgb, veil);
    float lit = clamp((away + edge_) / dot_ + 0.5, 0.0, 1.0) * step(0.01, edge_);
    color = mix(color, tone.rgb, tone.a * lit);
    float alpha = textured > 0.5 ? 1.0 : max(back.a, tone.a * lit);
    fragColor = vec4(color, 1.0) * alpha * there * qt_Opacity;
}
