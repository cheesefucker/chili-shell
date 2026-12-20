import QtQuick
import qs.effects

// A small instrument.
Scope {
    property real time: 0
    property real part: 0
    // See shaders/gauge.frag.
    property real look: 0

    shader: "gauge"
}
