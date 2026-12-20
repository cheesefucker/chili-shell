import QtQuick
import qs.components
import qs.effects
import qs.services

// A button of the bar that is filled with its value like a glass.
BarItem {
    id: root

    property string icon
    property string badge
    property real level: 0
    property color tone: Theme.primary
    property bool active: false
    property real size: 44
    property bool filled: active
    // Turns the icon, like a bell.
    property real swing: 0

    implicitHeight: size + 8

    Spring {
        id: lit

        target: root.active ? 1 : 0
        stiffness: 160
        damping: 16
    }

    Spring {
        id: depth

        target: Math.max(0, Math.min(1, root.level))
        stiffness: 110
        damping: 11
        precision: 0.001
    }

    FrameAnimation {
        running: root.visible && depth.value > 0.01 && (depth.running || root.near > 0.05)
        onTriggered: plate.time += Math.min(0.034, frameTime)
    }

    Rectangle {
        y: (parent.height - height) / 2
        width: 4 * lit.value
        height: 20 * lit.value
        radius: 2
        color: Theme.primary
    }

    ShaderEffect {
        id: plate

        readonly property real part: Math.max(0, Math.min(1, lit.value))
        readonly property real radius: (root.size / 2 - root.size * 0.18 * part) * root.grown
        readonly property real level: Math.max(0, Math.min(1, depth.value))
        readonly property real splash: Math.min(5, Math.abs(depth.velocity) * 5 + root.near * 1.6)
        readonly property color plate: Theme.mix(Theme.surfaceContainerHigh, Theme.primary, part * 0.16)
        readonly property color fill: Theme.mix(Theme.surfaceContainerHigh, root.tone, 0.42)
        readonly property size size: Qt.size(width, height)
        property real time: 0

        anchors.centerIn: parent
        anchors.horizontalCenterOffset: root.near * 9
        width: root.size * root.grown
        height: width
        fragmentShader: Qt.resolvedUrl("../shaders/liquid.frag.qsb")
    }

    Icon {
        anchors.centerIn: plate
        visible: root.badge === ""
        text: root.icon
        filled: root.filled
        color: Theme.mix(Theme.text, Theme.primary, plate.part)
        font.pixelSize: Math.round(root.size * 0.54)
        scale: root.grown
        rotation: root.swing
    }

    Label {
        anchors.centerIn: plate
        text: root.badge
        font.pixelSize: Math.round(root.size * 0.34)
        scale: root.grown
    }
}
