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
            readonly property string spare: Monitor.size((entry?.total ?? 0) - (entry?.used ?? 0))

            x: 15
            y: 10 + index * root.share
            width: root.width - 30
            height: root.share

            // A disk that is alone has the room to tell more.
            readonly property bool alone: height > 150

            Words {
                x: 3
                width: parent.width - percent.width - 14
                height: 34
                text: disk.entry?.path === "/" ? "Disk" : (disk.entry?.path ?? "").split("/").pop()
                elide: Text.ElideRight
            }

            Words {
                id: percent

                x: parent.width - width - 3
                height: 34
                text: `${Math.round(disk.taken * 100)}%`
                font.pixelSize: 25
                color: disk.taken > 0.9 ? Theme.error : Theme.text
            }

            Screen {
                y: 36
                width: parent.width
                height: disk.alone ? Math.min(52, parent.height - 130) : Math.max(14, parent.height - 72)

                Scope {
                    anchors.fill: parent
                    look: 2
                    time: root.time
                    part: disk.taken
                    fill: disk.taken > 0.9 ? Theme.error : Theme.text
                }
            }

            Column {
                x: 3
                anchors.bottom: parent.bottom
                width: parent.width - 6

                Pair {
                    width: parent.width
                    visible: disk.alone
                    title: "Whole"
                    text: Monitor.size(disk.entry?.total ?? 0)
                }

                Pair {
                    width: parent.width
                    visible: disk.alone
                    title: "Used"
                    text: Monitor.size(disk.entry?.used ?? 0)
                }

                Pair {
                    width: parent.width
                    title: "Free"
                    text: disk.alone ? disk.spare : `${disk.spare} of ${Monitor.size(disk.entry?.total ?? 0)}`
                    bad: disk.taken > 0.9
                }
            }
        }
    }
}
