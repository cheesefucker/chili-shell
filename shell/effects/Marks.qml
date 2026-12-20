import QtQuick
import qs.services

// A field of dots drawn by a shader. It draws itself only when something changes.
ShaderEffect {
    id: root

    required property string shader
    property real dot_: Theme.dot
    readonly property size size: Qt.size(width, height)
    readonly property color back: Theme.surface
    readonly property color low: Theme.low
    property color dim: Theme.textDim
    property color ink: Theme.text
    property color fill: Theme.text
    property color hot: Theme.accent

    fragmentShader: Qt.resolvedUrl(`../shaders/${shader}.frag.qsb`)
}
