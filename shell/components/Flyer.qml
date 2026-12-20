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
    // The hand has thrown it away: it goes on that way, and not back to the edge.
    property bool thrown: false
    property int delay: 0
    property alias faulty: body.faulty
    readonly property alias out: out.value
    readonly property alias speed: out.velocity

    ListView.onRemove: {
        ListView.delayRemove = true;
        leaving = true;
        depart();
    }

    function depart(): void {
        if (leaving && thrown && (Math.abs(side.value) > bodyWidth * 1.15 || !side.running))
            ListView.delayRemove = false;
    }

    // The list puts it to a new place at once, and it comes there from the last one. A transition
    // of the list would bring it to a wrong place if the others change their height meanwhile.
    property real stood: 0

    onYChanged: {
        if (out.born) {
            lag.value += stood - y;
            lag.start();
        }
        stood = y;
    }

    Spring {
        id: lag

        stiffness: 420
        damping: 40
        precision: 0.1
    }

    Timer {
        interval: root.delay + 1
        running: true
        onTriggered: out.born = true
    }

    Spring {
        id: out

        property bool born: false

        target: born && (!root.leaving || root.thrown) ? 1 : 0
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
        damping: 44
        precision: 0.1
        onValueChanged: root.depart()
        onRunningChanged: root.depart()
    }

    Tube {
        id: body

        x: Math.round(root.width - root.bodyWidth + (1 - out.value) * (root.bodyWidth + 40) + side.value)
        y: Math.round(lag.value)
        width: root.bodyWidth
        height: parent.height
        place: Qt.point(x, root.y + y)
        held: root.held
        moving: out.running || side.running || lag.running
        warm: root.leaving ? 1 : Math.max(0, Math.min(1, out.value * 1.3 - 0.15))
        opacity: Math.max(0, 1 - Math.abs(side.value) / (root.bodyWidth * 1.2))
    }
}
