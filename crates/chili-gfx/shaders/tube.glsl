layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float dot_;
    float crt;
    float gauss;
    float flash;
    float jolt;
    float seed;
    float ghost;
    float grip;
    float wide;
    float tall;
    float ratio;
    // The room around the picture for its shadow.
    float margin;
    // Makes the faults of the glass easier to see, for pictures.
    float strong;
    // How far it is from the truth: 0 for a plain screen, 1 for panels.
    float psy;
    float time;
    // How fast it moves.
    float rush;
    // How much light there is around what shines.
    float lit;
    // Where the magnet is, and how strong.
    vec4 touch;
    vec2 size;
    vec4 ink;
    vec4 dim;
    vec4 wave0;
    vec4 wave1;
    vec4 wave2;
    vec4 tone0;
    vec4 tone1;
    vec4 tone2;
    // Offsets of the last moments: the first two rows are x, the others are y.
    mat4 trail;
    // How much of the oil film there is on black.
    float oil;
    // How strong the grain is.
    float rough_;
    // It is turned this far, in radians, about this point from its middle.
    vec2 tilt;
    vec2 pivot;
};
