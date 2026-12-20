import QtQuick
import qs.components
import qs.effects
import qs.services


// The disks.
Part {
    id: root

    readonly property int count: Math.max(1, Math.min(3, Monitor.disks.length))
    readonly property real share: (height - 20) / count

    Component.onCompleted: Monitor.watchers++
    Component.onDestruction: Monitor.watchers--

    Repeater {
        model: Math.min(3, Monitor.disks.length)

        Item {
            id: disk

            required property int index
            readonly property var entry: Monitor.disks[index] ?? null
            readonly property real taken: Monitor.part(entry)

            x: 15
            y: 10 + index * root.share
            width: root.width - 30
            height: root.share

            Words {
                x: 3
                width: parent.width - percent.width - 14
                height: 30
                text: disk.entry?.path === "/" ? "Disk" : (disk.entry?.path ?? "").split("/").pop()
                elide: Text.ElideRight
            }

            Words {
                id: percent

                x: parent.width - width - 3
                height: 30
                text: `${Math.round(disk.taken * 100)}%`
                color: disk.taken > 0.9 ? Theme.error : Theme.text
            }

            Screen {
                y: 32
                width: parent.width
                height: Math.max(14, parent.height - 66)

                Scope {
                    anchors.fill: parent
                    look: 2
                    time: root.time
                    part: disk.taken
                    fill: disk.taken > 0.9 ? Theme.error : Theme.text
                }
            }

            Words {
                x: 3
                y: parent.height - 32
                height: 30
                text: Monitor.size(disk.entry?.used ?? 0)
                color: Theme.textDim
            }

            Words {
                x: parent.width - width - 3
                y: parent.height - 32
                height: 30
                text: `${Monitor.size((disk.entry?.total ?? 0) - (disk.entry?.used ?? 0))} free`
                color: Theme.textDim
            }
        }
    }
}
