import QtQuick

// Shows a picture in the colours of the screen.
Marks {
    id: root

    required property Item picture
    readonly property ShaderEffectSource source: ShaderEffectSource {
        sourceItem: root.picture
        hideSource: true
        // One sample for every dot.
        textureSize: Qt.size(Math.max(1, Math.round(root.width / root.dot_)), Math.max(1, Math.round(root.height / root.dot_)))
    }
    property real tone: 0

    shader: "cover"
}
