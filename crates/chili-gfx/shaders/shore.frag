#version 440

// The edge behind which another computer stands, as the surface of the same phosphor the drop of
// the pen is made of. The pointer melts into it where it leaves, and is let out where it comes: the
// surface swells there, swings and grows calm. It stays as a thin line for as long as there is a way.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float glow;
    float crt;
    // Seconds since the pointer went through, and since the surface sinks, or less than 0.
    float t;
    float sinks;
    // Seconds in which it sinks.
    float took;
    // 1 where the pointer comes, -1 where it leaves, and 0 while none has gone through.
    float way;
    // How much light the line has.
    float power;
    // The size, the place of the gate along the edge, and the edge: left, right, top, bottom.
    vec4 area;
    vec4 hue;
    // The middle of the line, and since when it is there.
    vec4 line;
};

float ease(float x) {
    x = clamp(x, 0.0, 1.0);
    return x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
}

// How far the surface stands from the edge at this distance from the gate.
float level(float u) {
    float a = abs(u);
    // The line runs out from its middle and ends softly.
    float along = abs(u + area.z - line.x);
    float reach = 300.0 * (1.0 - exp(-line.y * 5.0)) + 0.01;
    float thread = 2.4 * smoothstep(reach, reach * 0.35, along);
    // The swelling: it rises at once and swings out like a spring.
    float rise = way > 0.0 ? ease(t / 0.07) : ease(t / 0.11);
    float swing = rise * exp(-t * (way > 0.0 ? 6.5 : 8.0)) * (0.62 + 0.38 * cos(t * 17.0));
    float wide = mix(26.0, 74.0, 1.0 - exp(-t * 5.0));
    float bump = (way > 0.0 ? 30.0 : 24.0) * swing * exp(-u * u / (2.0 * wide * wide));
    // Rings go along the surface, each slower and lower than the one before.
    float front = t * 560.0;
    float ring = 4.2 * exp(-t * 3.4) * exp(-a / 210.0) * cos(a * 0.052 - t * 25.0) * smoothstep(front, front - 70.0, a) * smoothstep(8.0, 60.0, a);
    float h = thread + (way == 0.0 ? 0.0 : bump + ring);
    if (sinks >= 0.0) {
        float gone = ease(sinks / took);
        h = h * (1.0 - gone) * smoothstep(320.0 * (1.0 - gone) + 1.0, 200.0 * (1.0 - gone), along);
    }
    return h;
}

float join(float a, float b, float k) {
    float h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

void over(inout vec4 under, vec3 color, float alpha) {
    under = vec4(color, 1.0) * alpha + under * (1.0 - alpha);
}

void main() {
    vec2 p = qt_TexCoord0 * area.xy;
    bool side = area.w < 1.5;
    float d = area.w < 0.5 ? p.x : area.w < 1.5 ? area.x - p.x : area.w < 2.5 ? p.y : area.y - p.y;
    float u = (side ? p.y : p.x) - area.z;
    float h = level(u);
    float lean = (level(u + 1.0) - level(u - 1.0)) * 0.5;
    float far = (d - h) / sqrt(1.0 + lean * lean);
    // The pointer itself, on its way in or out.
    float gone = way > 0.0 ? 1.0 - ease(t / 0.16) : ease(t / 0.15);
    float round = 6.5 * (way > 0.0 ? 1.0 - ease((t - 0.10) / 0.16) : 1.0 - ease((t - 0.08) / 0.09));
    if (way == 0.0) {
        round = 0.0;
    }
    if (round > 0.05) {
        float drop = length(vec2(d - mix(way > 0.0 ? 22.0 : 9.0, -7.0, gone), u)) - round;
        far = join(far, drop, 16.0);
    }

    float thick = side ? area.x : area.y;
    float calm = exp(-abs(u + area.z - line.x) / 130.0);
    float fresh = clamp(exp(-t * 2.2) * exp(-abs(u) / 150.0) * 1.2, 0.0, 1.0);
    if (sinks >= 0.0) {
        fresh *= 1.0 - ease(sinks / took);
    }
    if (way == 0.0) {
        fresh = 0.0;
    }
    float light = power * mix(0.55, 1.0, max(calm, fresh));
    // Nothing is where the surface is flat on the edge.
    float body = smoothstep(0.15, 1.6, h) + smoothstep(0.5, 3.0, round);
    body = clamp(body, 0.0, 1.0);

    // The colours of the drop: the phosphor of the theme, and white where it is fresh.
    vec3 color = mix(mix(hue.rgb, vec3(1.0), 0.25), vec3(1.0), fresh * fresh);
    float row = 0.5 + 0.5 * cos(p.y * 2.0944);
    float lines = mix(1.0, smoothstep(0.1, 0.75, row), (1.0 - fresh) * min(crt, 1.0) * 0.5);
    float out_ = max(far, 0.0);
    fragColor = vec4(0.0);
    float halo = exp(-out_ / 4.0) * 0.40 + exp(-out_ / 13.0) * 0.20 * (0.35 + 0.65 * max(calm, fresh));
    over(fragColor, hue.rgb, halo * (0.35 + 0.65 * glow) * light * body);
    float inside = clamp(0.5 - far, 0.0, 1.0);
    // Deeper is darker, as in glass.
    float deep = exp(min(far, 0.0) / 9.0);
    over(fragColor, color, inside * mix(0.16, 0.46, deep) * lines * light * body);
    float edge = clamp(1.25 - abs(far + 0.65), 0.0, 1.0);
    over(fragColor, color, edge * mix(0.75, 0.95, fresh) * light * body);
    fragColor *= smoothstep(thick, thick * 0.7, d) * qt_Opacity;
}
