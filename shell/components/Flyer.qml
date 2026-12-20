import QtQuick
import qs.effects
import qs.services

// Something in a list that jumps out of the right edge, and flies back before the list
// drops it. A finger may push it aside.
Item {
    id: root

    default property alias content: body.data
    property real bodyWidth: width
    property real pushed: 0
    property bool leaving: false
    property int delay: 0
    readonly property alias out: out.value
    readonly property alias speed: out.velocity
    signal landed

    ListView.onRemove: {
        ListView.delayRemove = true;
        leaving = true;
    }

    Timer {
        interval: root.delay + 1
        running: true
        onTriggered: {
            out.born = true;
            root.landed();
        }
    }

    Spring {
        id: out

        property bool born: false

        target: born && !root.leaving ? 1 : 0
        stiffness: root.leaving ? 260 : 150
        damping: root.leaving ? 30 : 15
        precision: 0.002
        onRunningChanged: {
            if (!running && root.leaving)
                root.ListView.delayRemove = false;
        }
    }

    Spring {
        id: side

        target: root.pushed
        stiffness: 520
        damping: 34
        precision: 0.1
    }

    Item {
        id: body

        x: root.width - root.bodyWidth + (1 - out.value) * (root.bodyWidth + 40) + side.value
        width: root.bodyWidth
        height: parent.height
        scale: 0.6 + 0.4 * Math.min(1.1, out.value)
        rotation: Math.max(-5, Math.min(5, -out.velocity * 0.8 + side.velocity * 0.004))
        opacity: Math.max(0, 1 - Math.abs(side.value) / (root.bodyWidth * 1.2))
    }
}
