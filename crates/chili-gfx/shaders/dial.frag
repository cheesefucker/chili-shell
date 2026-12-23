#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    // How far the broken ring has turned, in rounds.
    float turn;
    // How many keys were typed.
    float count;
    // From 0, when a key was pressed, to 1.
    float pulse;
    // How hard it works, how wrong the last word was, how far it is open: from 0 to 1.
    float work;
    float fault;
    float open_;
    // The hand of the seconds, in rounds.
    float second;
};

#include "dots.glsl"

const float ROUND = 6.2831853;
const float CELLS = 24.0;

// The dial of a lock: seconds around it, a ring that turns, a cell for every key that was typed, and
// what it hears at both sides. The fill is the colour of the alarm.
void main() {
    vec2 p = here(), a = area();
    float beat = floor(fault * 14.0), row = floor(p.y / 2.0);
    if (fault > 0.0 && random(vec2(row, beat)) < 0.6)
        p.x += floor((random(vec2(row, beat + 7.0)) - 0.5) * 44.0 * fault);
    vec2 c = p + 0.5 - floor(a * 0.5);
    float r = length(c), rim = floor(a.y * 0.5) - 1.0;
    float way = fract(atan(c.x, -c.y) / ROUND + 1.0);
    float wrong = step(0.02, fault);
    vec3 bright = mix(ink.rgb, fill.rgb, wrong), middle = mix(dim.rgb, fill.rgb, wrong * 0.7);
    vec4 result = vec4(0.0);

    // What it hears: every key runs away from it to both sides.
    float far = abs(c.x) - rim - 5.0, reach = a.x * 0.5 - rim - 5.0;
    if (far >= 0.0 && reach > 0.0) {
        float i = floor(far / 3.0), left = 1.0 - far / reach;
        float ring = i * 3.0 - pulse * reach * 1.3;
        float up = 0.05 + 0.2 * noise(vec2(i * 0.55, time * 2.2)) + work * 0.45 * noise(vec2(i * 0.9 - turn * 40.0, 3.0));
        up += (1.0 - pulse) * 0.85 * exp(-ring * ring / 160.0) + fault * random(vec2(i, beat));
        float tall = max(1.0, up * left * rim), high = abs(c.y);
        if (mod(far, 3.0) < 2.0 && high <= tall)
            result = vec4(high > tall - 2.0 && tall > 3.0 ? bright : dither(p, 0.25 + 0.75 * left) ? middle : low.rgb, 1.0);
    }

    // The seconds.
    float tick = floor(way * 60.0), long_ = mod(tick, 5.0) < 0.5 ? 6.0 : 3.0;
    if (r <= rim && r > rim - long_ && fract(way * 60.0) < 0.45)
        result = vec4(abs(tick - floor(second * 60.0)) < 0.5 ? hot.rgb : way < second ? middle : mix(low.rgb, dim.rgb, 0.3), 1.0);

    // The ring that turns, and one more against it.
    float apart = open_ * 5.0;
    float outer = rim - 9.0 + apart * 0.6;
    if (r <= outer && r > outer - 2.0 && fract((way + turn) * 3.0) < 0.78 - 0.3 * work)
        result = vec4(mix(middle, bright, max(work, open_)), 1.0);
    if (r <= outer - 3.0 && r > outer - 4.0 && fract((way - turn * 1.7) * 5.0) < 0.35)
        result = vec4(hot.rgb, 1.0);

    // A cell for every key. The second round is in the other colour.
    float inner = rim - 15.0, cell = floor(way * CELLS);
    if (r <= inner && r > inner - 5.0 && fract(way * CELLS) > 0.18) {
        float typed = mix(count, CELLS, open_);
        vec3 tone = cell < typed - CELLS ? hot.rgb : cell < typed ? bright : low.rgb;
        if (cell == floor(typed) - 1.0 && open_ < 0.5 && typed < CELLS)
            tone = mix(hot.rgb, fill.rgb, wrong);
        result = vec4(tone, 1.0);
    }

    // Its heart, with waves that go out of it.
    float heart = inner - 8.0;
    if (r <= heart) {
        float wave = sin(r * 0.55 - time * 1.8 - pulse * 9.0);
        bool lit = dither(p, 0.12 + 0.4 * smoothstep(0.2, 1.0, wave) * r / heart + 0.35 * (1.0 - pulse) + 0.5 * open_);
        result = vec4(r > heart - 1.0 ? middle : lit ? mix(low.rgb, dim.rgb, 0.25) : back.rgb, 1.0);
    }
    fragColor = result * qt_Opacity;
}
