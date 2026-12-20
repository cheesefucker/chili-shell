import QtQuick
import qs.effects
import qs.services

// Something in a list that jumps out of the right edge, and flies back before the list
// drops it. A finger may push it aside.
Item {
    id: root

    default property alias content: body.content
    property real bodyWidth: width
    property real pushed: 0
    // The finger is still on it.
    property bool held: false
    property bool leaving: false
    property int delay: 0
    property alias faulty: body.faulty
    readonly property alias out: out.value
    readonly property alias speed: out.velocity

    ListView.onRemove: {
        ListView.delayRemove = true;
        leaving = true;
    }

    Timer {
        interval: root.delay + 1
        running: true
        onTriggered: out.born = true
    }

    Spring {
        id: out

        property bool born: false

        target: born && !root.leaving ? 1 : 0
        stiffness: 420
        damping: 40
        precision: 0.002
        onRunningChanged: {
            if (!running && root.leaving)
                root.ListView.delayRemove = false;
        }
    }

    Spring {
        id: side

        target: root.pushed
        held: root.held
        stiffness: 520
        damping: 34
        precision: 0.1
    }

    Tube {
        id: body

        x: Math.round(root.width - root.bodyWidth + (1 - out.value) * (root.bodyWidth + 40) + side.value)
        width: root.bodyWidth
        height: parent.height
        place: Qt.point(x, 0)
        held: root.held
        moving: out.running || side.running
        warm: root.leaving ? 1 : Math.max(0, Math.min(1, out.value * 1.3 - 0.15))
        opacity: Math.max(0, 1 - Math.abs(side.value) / (root.bodyWidth * 1.2))
    }
}
