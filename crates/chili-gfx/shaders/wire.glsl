layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    // Half of the width of the strip.
    float room;
    // How far the second colours go their own way in the middle.
    float astray;
    // Where it begins and ends, and where it is drawn to on its way: x, y, x, y.
    vec4 ends;
    vec4 pulls;
    vec4 tone;
};
