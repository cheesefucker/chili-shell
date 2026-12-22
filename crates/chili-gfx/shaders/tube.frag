#version 440
#extension GL_GOOGLE_include_directive : require

// The glass that everything is seen through: lines, the mask, glow, colours that run apart,
// waves and faults. Panels also get grain, flares and colours that flow.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(binding = 1) uniform sampler2D source;
// See glow.frag.
layout(binding = 2) uniform sampler2D lamp;

#include "tube.glsl"

// Without a sine: it is asked for every pixel of the screen.
float random(vec2 p) {
    vec3 q = fract(p.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

vec3 turn(vec3 c, float angle) {
    const vec3 k = vec3(0.57735);
    return c * cos(angle) + cross(k, c) * sin(angle) + k * dot(k, c) * (1.0 - cos(angle));
}

float rich(vec3 c) {
    float high = max(c.r, max(c.g, c.b));
    return (high - min(c.r, min(c.g, c.b))) / max(high, 0.05) * smoothstep(0.25, 0.7, high);
}

void ripple(vec4 wave, vec4 tone, vec2 p, inout vec2 shift, inout vec3 tint, inout float apart) {
    if (wave.w <= 0.0)
        return;
    vec2 away = p - margin - wave.xy;
    float far = max(length(away), 1.0);
    float k = far - wave.z * 620.0;
    if (abs(k) >= 66.0)
        return;
    float g = cos(k / 66.0 * 1.5708);
    g *= g * wave.w * exp(-wave.z * 2.8);
    shift -= away / far * g * 12.0;
    tint += tone.rgb * g * 0.5;
    apart += g * 3.0;
}

void main() {
    vec2 p = qt_TexCoord0 * size;
    if (ghost > 0.0) {
        // What the phosphor still remembers: the light is drawn out along the way.
        vec2 way = vec2(trail[1][1], trail[1][3]);
        float dice = random(floor(p * ratio));
        vec3 sum = vec3(0.0);
        float weight = 0.0;
        for (int i = 0; i < 16; i++) {
            float back = (float(i) + dice) / 16.0;
            vec4 old = texture(source, (p + way * (0.5 - back)) / size);
            float much = (1.0 - back) * (1.0 - back);
            vec3 tone = psy > 0.0 ? mix(old.rgb, abs(turn(dim.rgb, back * 1.6)) * max(old.r, max(old.g, old.b)), 0.7) : old.rgb;
            sum += tone * much;
            weight += much;
        }
        fragColor = vec4(sum / weight, 0.0) * smoothstep(1.0, 30.0, length(way)) * 2.2 * qt_Opacity;
        return;
    }
    vec2 shift = vec2(0.0);
    vec3 tint = vec3(0.0);
    float apart = 0.0;
    ripple(wave0, tone0, p, shift, tint, apart);
    ripple(wave1, tone1, p, shift, tint, apart);
    ripple(wave2, tone2, p, shift, tint, apart);
    // A magnet at the glass: the rays of the three colours miss their dots, each in its own way.
    float field = 0.0;
    vec2 astray = vec2(0.0);
    vec3 stain = vec3(0.0);
    if (abs(touch.z) > 0.002) {
        vec2 away = p - margin - touch.xy;
        float far = length(away);
        field = exp(-far * far / 11000.0) * touch.z;
        shift += away * field * 0.08;
        astray = (away * 0.1 + vec2(-away.y, away.x) * 0.09) * field;
        // Rings that are drawn together when it is taken away.
        stain = cos(vec3(0.0, 2.1, 4.2) + far * 0.045 * (2.0 - touch.z) + atan(away.y, away.x + 0.001));
    }
    float row = floor(p.y / dot_ / 2.0);
    if (jolt > 0.01) {
        float torn = random(vec2(floor(row / 5.0), floor(seed * 24.0)));
        if (torn > 1.0 - jolt * 0.45) {
            float far = (random(vec2(row, floor(seed * 24.0))) - 0.5) * 60.0 * jolt;
            shift.x += far;
            apart += abs(far) * 0.22;
        }
        // Blocks that were read from a wrong place.
        vec2 block = floor(p / dot_ / vec2(36.0, 10.0));
        float lost = random(block + floor(seed * 9.0));
        if (lost > 1.0 - jolt * 0.06) {
            shift += (vec2(random(block + 3.0), random(block + 8.0)) - 0.5) * vec2(160.0, 60.0);
            apart += 6.0;
        }
    }
    if (gauss > 0.001) {
        shift += vec2(sin(p.y * 0.02 + gauss * 34.0), cos(p.x * 0.017 + gauss * 27.0)) * gauss * gauss * 26.0;
        apart += gauss * 8.0;
    }
    apart += min(3.0, rush * 0.002) * psy;
    vec2 at = (p + shift) / size;
    vec2 off = vec2(apart + (0.35 + 0.9 * strong) * crt + 0.45 * psy, 0.0) / size + astray / size;
    vec4 middle = texture(source, at), before = texture(source, at - off), after = texture(source, at + off);
    if (middle.a + before.a + after.a == 0.0) {
        // Beside the picture there is only its light.
        vec3 around = psy > 0.0 && lit > 0.0 ? texture(lamp, at).rgb * 2.0 * psy * lit : vec3(0.0);
        fragColor = vec4(around, 0.0) * qt_Opacity;
        return;
    }
    // Lines, letters and icons stay sharp, the noise lives on the dark ground around them.
    float sharp = smoothstep(0.22, 0.5, max(max(middle.r, max(middle.g, middle.b)), max(max(before.r, max(before.g, before.b)), max(after.r, max(after.g, after.b)))));
    // A picture without letters is seen through all of the glass.
    sharp *= 1.0 - strong;
    vec3 color = mix(vec3(before.r, middle.g, after.b), middle.rgb, sharp);
    float there = max(middle.a, max(before.a, after.a) * step(0.5, apart));
    vec3 light_ = vec3(0.0);
    if (psy > 0.0) {
        vec4 soft = lit > 0.0 ? texture(lamp, at) : vec4(0.0, 0.0, 0.0, 0.5);
        float stream = soft.a * 2.0 - 1.0, much = rich(color);
        // Colours change along the streams, and black gets an oil film.
        color = max(turn(color, stream * 1.15 * much * psy), 0.0) * (1.0 + 0.3 * much * stream);
        vec3 film = 0.5 + 0.5 * cos(vec3(0.0, 2.1, 4.2) + stream * 2.4 + p.y * 0.004 + time * 0.2);
        color += film * (0.035 + 0.06 * max(0.0, stream)) * oil * psy * psy * there * (1.0 - max(color.r, max(color.g, color.b)));
        // What shines does not blind itself, or nothing could be read on it.
        light_ = soft.rgb * 2.0 * psy * lit * mix(1.0, 0.12 + 0.3 * (1.0 - smoothstep(0.1, 0.5, much)), there);
    }
    if (crt > 0.01) {
        vec2 d = vec2(3.4) / size, e = vec2(d.x, -d.y);
        vec3 glow = (texture(source, at + d).rgb + texture(source, at - d).rgb + texture(source, at + e).rgb + texture(source, at - e).rgb) * 0.18;
        color += glow * 0.42 * crt;
        float light = max(color.r, max(color.g, color.b));
        // The dark line is the lower half of every dot.
        // The lines belong to the screen: a picture that is turned or moves goes behind them.
        vec2 spot = floor(gl_FragCoord.xy);
        float line = step(0.5, fract((spot.y + 0.5) / (dot_ * ratio)));
        color *= mix(1.0, 1.0 - line * (0.4 - 0.2 * light + 0.12 * strong - 0.1 * psy), crt * (1.0 - sharp));
        float stripe = mod(spot.x, 3.0);
        color *= mix(vec3(1.0), stripe < 1.0 ? vec3(1.09, 0.95, 0.95) : stripe < 2.0 ? vec3(0.95, 1.09, 0.95) : vec3(0.95, 0.95, 1.09), crt * 0.8 * (1.0 - sharp));
        color *= 1.0 + 0.14 * crt;
        vec2 far = qt_TexCoord0 * 2.0 - 1.0;
        color *= 1.0 - strong * crt * (0.1 + 0.4 * smoothstep(0.5, 1.9, dot(far, far)));
        color += (random(floor(p * ratio)) - 0.5) * 0.035 * crt * there * (1.0 - sharp);
    }
    if (field != 0.0) {
        float strength = min(1.0, abs(field));
        color = max(color * (1.0 + stain * 0.75 * strength) + (0.5 + 0.5 * stain) * 0.13 * strength * there, 0.0);
    }
    color += tint * (0.25 + dot(color, vec3(0.5))) * there;
    if (gauss > 0.001)
        color += gauss * 0.35 * there * (0.5 + 0.5 * sin(vec3(0.0, 2.0, 4.0) + p.xyx * 0.012 + gauss * 14.0));
    color = mix(color, ink.rgb * there, clamp(flash, 0.0, 1.0));
    color = clamp(color, 0.0, there);
    if (psy > 0.0) {
        // Grain that never stays. It changes ten times a second, however smooth the rest is.
        float beat = floor(time * 10.0) / 10.0;
        vec2 bit = floor(p * ratio);
        float grain = random(bit + fract(beat * 7.13) * 91.0) - 0.5;
        float rough = random(floor(bit / 2.0) + fract(beat * 5.7) * 57.0) - 0.5;
        float bright = max(color.r, max(color.g, color.b));
        color += (grain * 0.2 + rough * 0.12) * (0.35 + 0.65 * smoothstep(0.0, 0.25, bright)) * (1.0 - 0.6 * smoothstep(0.6, 1.0, bright)) * there * sqrt(psy) * rough_ * (1.0 - sharp);
        color = clamp(color, 0.0, there);
        light_ *= 1.0 + grain * 1.1;
    }
    // Light goes over the edge, without covering what is there.
    fragColor = vec4(color + light_ * (1.0 - 0.5 * color), there) * qt_Opacity;
}
