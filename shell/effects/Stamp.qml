import QtQuick
import Quickshell.Widgets
import qs.services

// The icon of a program in the colours of the shell.
Item {
    id: root

    property alias source: picture.source
    property alias asynchronous: picture.asynchronous
    property real size: 24
    property color ink: Theme.text

    implicitWidth: size
    implicitHeight: size

    IconImage {
        id: picture

        anchors.fill: parent
    }

    ShaderEffectSource {
        id: layer

        sourceItem: picture
        hideSource: true
        visible: false
        smooth: true
        textureSize: Qt.size(root.width * 2, root.height * 2)
    }

    Marks {
        readonly property ShaderEffectSource source: layer

        anchors.fill: parent
        dot_: 1
        ink: root.ink
        shader: "stamp"
    }
}
