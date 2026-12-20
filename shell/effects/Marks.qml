import QtQuick
import qs.services

// A field of marks drawn by a shader. It draws itself only when something changes.
ShaderEffect {
    id: root

    required property string shader
    property Waves waves: null
    readonly property size size: Qt.size(width, height)
    // Its place among the waves.
    property point origin: Qt.point(x, y)
    property real shown: 1
    readonly property vector4d wave0: waves?.wave0 ?? Qt.vector4d(0, 0, 0, 0)
    readonly property vector4d wave1: waves?.wave1 ?? Qt.vector4d(0, 0, 0, 0)
    readonly property vector4d wave2: waves?.wave2 ?? Qt.vector4d(0, 0, 0, 0)
    readonly property vector4d tone0: waves?.tone0 ?? Qt.vector4d(0, 0, 0, 0)
    readonly property vector4d tone1: waves?.tone1 ?? Qt.vector4d(0, 0, 0, 0)
    readonly property vector4d tone2: waves?.tone2 ?? Qt.vector4d(0, 0, 0, 0)
    readonly property vector3d pointer: waves?.pointer ?? Qt.vector3d(0, 0, 0)
    property color ink: Theme.text
    property color dim: Theme.hatch
    property color fill: Theme.primary
    property color hot: Theme.error

    fragmentShader: Qt.resolvedUrl(`../shaders/${shader}.frag.qsb`)
}
