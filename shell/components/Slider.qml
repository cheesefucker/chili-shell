import QtQuick
import qs.effects

// A value that is dragged.
Value {
    id: root

    readonly property alias pressed: grip.pressed

    signal moved(real part)
    signal dropped
    signal turned(int step)

    bright: grip.containsMouse || grip.pressed

    Grip {
        id: grip

        anchors.fill: parent
        anchors.leftMargin: -margin
        anchors.rightMargin: -margin
        margin: 8
        hoverEnabled: true
        onMoved: part => root.moved(part)
        onDropped: root.dropped()
        onTurned: step => root.turned(step)
    }
}
