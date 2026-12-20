import QtQuick

// A plane where only a share of the dots is lit.
Marks {
    property real level: 0.5

    shader: "tone"
}
