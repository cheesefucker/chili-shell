import QtQuick
import qs.components
import qs.effects
import qs.services


// The memory, and what did not fit into it.
Part {
    id: root

    readonly property real taken: Monitor.part(Monitor.memory)

    Component.onCompleted: Monitor.watchers++
    Component.onDestruction: Monitor.watchers--

    Words {
        id: used

        x: 18
        y: 6
        text: Monitor.gigabytes(Monitor.memory?.used ?? 0)
        font.pixelSize: 48
        color: root.taken > 0.9 ? Theme.error : Theme.text
    }

    Words {
        x: used.x + used.width + 8
        y: 34
        font.pixelSize: 19
        text: `/ ${Monitor.gigabytes(Monitor.memory?.total ?? 0)} GB`
        color: Theme.textDim
    }

    Words {
        x: parent.width - width - 18
        y: 14
        text: "Memory"
    }

    Words {
        x: parent.width - width - 18
        y: 37
        text: `${Math.round(root.taken * 100)}%`
        font.pixelSize: 23
        color: root.taken > 0.9 ? Theme.error : Theme.text
    }

    Screen {
        x: 15
        y: 76
        width: parent.width - 30
        height: 52

        Scope {
            anchors.fill: parent
            look: 2
            time: root.time
            part: root.taken
            fill: root.taken > 0.9 ? Theme.error : Theme.text
        }
    }

    Column {
        x: 18
        y: 140
        width: parent.width - 36

        Pair {
            width: parent.width
            title: "Free"
            text: `${Monitor.gigabytes((Monitor.memory?.total ?? 0) - (Monitor.memory?.used ?? 0))} GB`
        }

        Pair {
            width: parent.width
            title: "Cache"
            text: `${Monitor.gigabytes(Monitor.cached)} GB`
        }

        Pair {
            width: parent.width
            title: "Swap"
            text: Monitor.swap.total > 0 ? `${Monitor.gigabytes(Monitor.swap.used)} / ${Monitor.gigabytes(Monitor.swap.total)} GB` : "None"
        }

        Item {
            width: 1
            height: 6
        }

        Meter {
            width: parent.width
            height: 12
            visible: Monitor.swap.total > 0
            part: Monitor.part(Monitor.swap)
            fill: part > 0.8 ? Theme.error : Theme.text
        }
    }
}
