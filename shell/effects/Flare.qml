import QtQuick
import qs.services

// A light with rays, drawn out to the sides like in an old lens.
ShaderEffect {
    property color tone: Theme.accent
    property real power: 1
    readonly property size size: Qt.size(width, height)

    width: 180
    height: 60
    visible: power > 0
    fragmentShader: Qt.resolvedUrl("../shaders/flare.frag.qsb")
}
