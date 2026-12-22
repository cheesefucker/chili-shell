#version 440

// The wallpaper taken apart: what is near goes further than what is far when the pointer moves,
// and for a moment single things of it break like a bad signal, while the rest stands.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(binding = 1) uniform sampler2D source;
// Red is how near a point is, green the number of its thing.
layout(binding = 2) uniform sampler2D map;
// The picture without the thing at every point.
layout(binding = 3) uniform sampler2D behind;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    vec2 size;
    vec4 accent;
    // How far the nearest goes, in pixels.
    vec2 shift;
    float count;
    float dot_;
    // The number of a thing, or -1 for a layer between two depths; the depths; the kind.
    vec4 what[4];
    // The seed, how strong it is now, how far it goes in pixels.
    vec4 how[4];
};

float random(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

// Beyond its edge the picture is seen in a mirror.
vec2 inside(vec2 p) {
    return size - abs(size - abs(p));
}

vec3 seen(vec2 p) {
    return texture(source, inside(p) / size).rgb;
}

bool belongs(vec2 p, vec4 w) {
    ivec2 last = textureSize(map, 0) - 1;
    vec2 at = texelFetch(map, clamp(ivec2(p / size * vec2(last + 1)), ivec2(0), last), 0).rg;
    if (w.x < 0.0)
        return at.r >= w.y && at.r <= w.z;
    return abs(at.g * 255.0 - w.x) < 0.5;
}

void main() {
    vec2 p = qt_TexCoord0 * size;
    // What is seen here after everything has moved by its depth. The middle stands.
    vec2 u = p;
    if (dot(shift, shift) > 0.0) {
        for (int i = 0; i < 6; i++)
            u = p - shift * (texture(map, inside(u) / size).r - 0.4);
    }
    vec3 color = seen(u);
    for (int i = 0; i < int(count); i++) {
        vec4 w = what[i];
        float seed = how[i].x, power = how[i].y, far = how[i].z;
        if (power <= 0.0)
            continue;
        // It jumps, and does not flow.
        float beat = floor(time * 15.0) + seed, slow = floor(time * 5.0) + seed;
        float tall = random(vec2(floor(u.y / 64.0), slow)) < 0.5 ? 6.0 : random(vec2(floor(u.y / 64.0), slow + 3.0)) < 0.5 ? 16.0 : 32.0;
        float row = floor(u.y / tall);
        float chance = random(vec2(row, beat)), side = random(vec2(row, slow + 7.0)) * 2.0 - 1.0;
        vec2 off = vec2(0.0);
        float split = 3.0 + far * 0.12 * power;
        bool gone = false;
        if (w.w < 0.5) {
            // Rows of it slide apart.
            off.x = chance < 0.35 + 0.55 * power ? side * abs(side) * far * power : 0.0;
        } else if (w.w < 1.5) {
            // All of it is at a wrong place, and sometimes nowhere.
            off = (vec2(random(vec2(slow, 1.0)), random(vec2(slow, 2.0))) * 2.0 - 1.0) * vec2(far, far * 0.3) * power;
            off.x += chance < 0.15 ? side * far * 0.4 : 0.0;
            split *= 2.2;
            gone = random(vec2(beat, 5.0)) < 0.22 * power;
        } else if (w.w < 2.5) {
            // Its blocks are mixed up.
            vec2 cell = floor(u / vec2(56.0, 28.0));
            if (random(cell + slow) < 0.65 * power)
                off = floor((vec2(random(cell + slow + 1.0), random(cell + slow + 2.0)) * 2.0 - 1.0) * vec2(far, far * 0.6) / 14.0) * 14.0;
        } else if (w.w < 3.5) {
            // Its colours are drawn out along the rows.
            float wide = 10.0 + 120.0 * random(vec2(row, slow)) * power;
            off.x = chance < 0.75 ? mod(u.x + side * 40.0, wide) : 0.0;
            split *= 0.6;
        }
        vec3 rest = vec3(0.0);
        bool own = belongs(u, w);
        if (own)
            rest = texture(behind, inside(u) / size).rgb;
        bool any_ = false;
        vec3 now = own ? rest : color;
        for (int c = 0; c < 3 && !gone; c++) {
            vec2 q = u - off - vec2(split * float(c - 1) * power, 0.0);
            if (belongs(q, w)) {
                now[c] = seen(q)[c];
                any_ = true;
            }
        }
        if (w.w > 3.5 && own) {
            // Only its shape is left: lines of light, brighter at the edge.
            float edge = 0.0;
            for (int k = 0; k < 4; k++) {
                vec2 d = k < 2 ? vec2(k == 0 ? 4.0 : -4.0, 0.0) : vec2(0.0, k == 2 ? 4.0 : -4.0);
                edge = max(edge, belongs(u + d, w) ? 0.0 : 1.0);
            }
            float grey = dot(seen(u), vec3(0.3, 0.59, 0.11));
            float line = step(0.5, fract(u.y / (dot_ * 4.0) - time * 3.0));
            vec3 light = accent.rgb * (0.15 + grey * 0.9) * (0.45 + 0.55 * line) + accent.rgb * edge;
            float much = random(vec2(beat, 9.0)) < 0.2 ? 0.25 : 1.0;
            now = mix(seen(u), mix(rest, light, 0.85), much * min(1.0, power * 1.5));
        } else if (any_) {
            // Stronger than it was, with a bright row here and there.
            float grey = dot(now, vec3(0.3, 0.59, 0.11));
            now = clamp(mix(vec3(grey), now, 1.0 + 0.5 * power), 0.0, 1.0);
            if (random(vec2(row, beat + 11.0)) < 0.05 * power)
                now = mix(now, accent.rgb, 0.7);
        }
        color = now;
    }
    fragColor = vec4(color, 1.0) * qt_Opacity;
}
