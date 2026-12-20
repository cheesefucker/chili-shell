import QtQuick
import qs.services

// A picture with round corners and an edge, drawn in one pass.
ShaderEffect {
    // Something with a texture: an image, or the picture of an item.
    required property var source
    property real corner: 0
    property real edge_: 0
    property real veil: 0
    property vector4d crop: Qt.vector4d(0, 0, 1, 1)
    // What a clear picture shows through, and its part behind it, until fill covers it.
    property var under: source
    property vector4d below: crop
    property real fill: 1
    property color tone: "transparent"
    readonly property color back: Theme.surface
    readonly property size size: Qt.size(width, height)

    fragmentShader: Qt.resolvedUrl("../shaders/card.frag.qsb")
}
