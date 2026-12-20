import QtQuick
import qs.effects
import qs.services

// A value that is dragged.
Item {
    id: root

    property real level: 0
    property color fill: Theme.text
    readonly property alias pressed: grip.held

    signal moved(real part)
    signal dropped
    signal turned(int step)

    implicitHeight: 36

    Marks {
        readonly property real level: Math.max(0, Math.min(1, root.level))
        readonly property real grab: grip.strength
        readonly property real time: visible ? Look.time : 0

        anchors.fill: parent
        shader: "level"
        fill: root.fill
    }

    Grip {
        id: grip

        anchors.fill: parent
        anchors.leftMargin: -margin
        anchors.rightMargin: -margin
        margin: 14
        level: root.level
        hoverEnabled: true
        onMoved: part => root.moved(part)
        onDropped: root.dropped()
        onTurned: step => root.turned(step)
    }
}
