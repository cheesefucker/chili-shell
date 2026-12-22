#version 440

// The wallpaper taken apart: what is near goes further than what is far when the pointer moves,
// and for a moment the lines of single things slide aside and tear their edges, while the rest
// stands. The colours stay as they are.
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
    // How far the nearest goes, in pixels.
    vec2 shift;
    float count;
    float dot_;
    // The number of a thing, or -1 for a layer between two depths; the depths.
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
        float seed = how[i].x, power = how[i].y, far = how[i].z, off = 0.0;
        if (power <= 0.0)
            continue;
        // It jumps, and does not flow.
        float beat = floor(time * 14.0) + seed;
        // Lines of the screen; a few of them side by side are torn together, and not all at once.
        float line = floor(u.y / (dot_ * 2.0));
        float band = floor(line / (3.0 + floor(random(vec2(floor(line / 24.0), beat)) * 9.0)));
        if (random(vec2(band, beat)) < 0.25 + 0.45 * power) {
            float side = random(vec2(band, beat + 7.0)) * 2.0 - 1.0;
            float own = random(vec2(line, beat + 3.0)) * 2.0 - 1.0;
            off = (side * abs(side) * 0.7 + own * 0.3) * far * power;
        }
        vec2 q = u - vec2(off, 0.0);
        if (off == 0.0)
            continue;
        if (belongs(q, w))
            color = seen(q);
        else if (belongs(u, w))
            color = texture(behind, inside(u) / size).rgb;
    }
    fragColor = vec4(color, 1.0) * qt_Opacity;
}
