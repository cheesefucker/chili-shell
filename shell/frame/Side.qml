import QtQuick
import qs.services

// One side of the border.
ShaderEffect {
    id: root

    // The screen, the inside of the border, and where this strip is on the screen.
    required property size area
    required property vector4d inner
    property point place: Qt.point(x, y)

    readonly property real radius: Daemon.frameRounding
    readonly property color fill: Theme.surface
    readonly property color line: Theme.text
    readonly property real dot_: Theme.dot
    readonly property size size: Qt.size(width, height)
    readonly property point offset: place

    fragmentShader: Qt.resolvedUrl("../shaders/frame.frag.qsb")
}
