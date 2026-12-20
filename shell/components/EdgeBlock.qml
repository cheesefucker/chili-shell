import QtQuick
import qs.services

// A block that comes out of the right border like a drop: it stretches the border, breaks
// off and hangs beside it. For lists: it flows back before the list drops it.
Item {
    id: root

    default property alias content: body.data
    property real blockWidth: 300
    // How far it is pushed back by a finger.
    property real pushed: 0
    property real out: 0
    property bool leaving: false

    readonly property real edge: width - Daemon.frameThickness
    readonly property real start: width - out * (blockWidth + Theme.blockGap + Daemon.frameThickness) + pushed
    // Between the block and the border. Negative while a part is still behind it.
    readonly property real gap: edge - start - blockWidth

    Component.onCompleted: out = 1

    Behavior on out {
        enabled: !root.leaving

        Motion {
            duration: 700
        }
    }
    Behavior on blockWidth {
        Motion {
            duration: Theme.durationShort
        }
    }

    ListView.onRemove: leave.start()

    SequentialAnimation {
        id: leave

        PropertyAction {
            target: root
            property: "ListView.delayRemove"
            value: true
        }
        PropertyAction {
            target: root
            property: "leaving"
            value: true
        }
        NumberAnimation {
            target: root
            property: "out"
            to: 0
            duration: Theme.durationLong
            easing.type: Easing.InOutCubic
        }
        PropertyAction {
            target: root
            property: "ListView.delayRemove"
            value: false
        }
    }

    ShaderEffect {
        readonly property real reach: 44
        readonly property real radius: 24
        readonly property real edge: root.edge
        // Grows as the block appears and is gone when it hangs on its own.
        readonly property real pull: reach * Math.max(0, Math.min(1, (root.width - root.start) / 60)) * Math.max(0, Math.min(1, 1 - root.gap / Theme.blockGap))
        readonly property color fill: Theme.surface
        readonly property size size: Qt.size(width, height)
        readonly property point center: Qt.point(root.start + root.blockWidth / 2, height / 2)
        readonly property size extent: Qt.size(root.blockWidth / 2, root.height / 2)

        y: -reach
        width: root.width
        height: root.height + 2 * reach
        fragmentShader: Qt.resolvedUrl("../shaders/drop.frag.qsb")
    }

    Item {
        id: body

        x: root.start
        width: root.blockWidth
        height: root.height
    }
}
