import QtQuick
import qs.components
import qs.effects
import qs.services

// Load of the computer.
Part {
    id: root

    title: "Hardware"

    readonly property real peak: Math.max(10240, ...Monitor.traffic)

    wanted: rows.height + 14
    Component.onCompleted: Monitor.watchers++
    Component.onDestruction: Monitor.watchers--

    Column {
        id: rows

        x: 8
        y: 8
        width: parent.width - 16
        spacing: 6

        Load {
            title: "CPU"
            text: `${Monitor.cpu?.percent ?? 0}%`
            part: (Monitor.cpu?.percent ?? 0) / 100
        }

        Load {
            visible: Monitor.gpu !== null
            title: "GPU"
            text: Monitor.gpu?.temperature > 0 ? `${Monitor.gpu.temperature}°` : `${Monitor.gpu?.percent ?? 0}%`
            part: (Monitor.gpu?.percent ?? 0) / 100
        }

        Load {
            title: "RAM"
            text: `${((Monitor.memory?.used ?? 0) / 1073741824).toFixed(1)}G`
            part: Monitor.part(Monitor.memory)
        }

        Load {
            visible: Monitor.network !== null
            title: "Net"
            finite: false
            text: Monitor.size((Monitor.network?.received ?? 0) + (Monitor.network?.sent ?? 0)).replace(/ (.)?B?$/, "$1")
            part: ((Monitor.network?.received ?? 0) + (Monitor.network?.sent ?? 0)) / root.peak
        }

        Repeater {
            // By number, so that a new answer does not make the rows anew.
            model: Math.min(2, Monitor.disks.length)

            Load {
                required property int index
                readonly property var entry: Monitor.disks[index] ?? null

                title: Monitor.disks.length > 1 ? (entry?.path ?? "").split("/").pop() || "/" : "Disk"
                text: `${Math.round(part * 100)}%`
                part: Monitor.part(entry)
            }
        }
    }

    component Load: Value {
        id: load

        // Full is bad.
        property bool finite: true
        property real part: 0

        width: rows.width
        level: filling.value
        fill: finite && part > 0.9 ? Theme.error : Theme.pick

        Spring {
            id: filling

            target: load.part
            stiffness: 120
            damping: 22
            precision: 0.001
        }
    }
}
