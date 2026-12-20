import QtQuick
import qs.components
import qs.effects
import qs.services


// The programs that take the most.
Part {
    id: root

    property string order: "cpu"
    readonly property var most: Tasks.all.slice().sort((a, b) => b[order] - a[order]).slice(0, 6)
    readonly property real summit: Math.max(0.01, most[0]?.[order] ?? 0)

    Component.onCompleted: Tasks.watchers++
    Component.onDestruction: Tasks.watchers--

    Words {
        x: 18
        y: 8
        height: 32
        text: "Programs"
    }

    Tabs {
        x: parent.width - width - 14
        y: 8
        model: [["cpu", "Processor"], ["memory", "Memory"]]
        current: root.order
        onPicked: name => root.order = name
    }

    Words {
        anchors.centerIn: parent
        visible: root.most.length === 0
        text: "Counting"
        color: Theme.textDim
    }

    Repeater {
        model: root.most.length

        Item {
            id: row

            required property int index
            readonly property var task: root.most[index] ?? null

            x: 18
            y: 46 + index * 30
            width: root.width - 36
            height: 30

            Words {
                width: 250
                height: parent.height
                font.pixelSize: 18
                text: row.task?.name ?? ""
                elide: Text.ElideRight
            }

            Words {
                x: 262
                height: parent.height
                visible: row.task?.count > 1
                text: `×${row.task?.count}`
                color: Theme.textDim
            }

            Meter {
                x: 320
                y: 9
                width: parent.width - 530
                height: 12
                part: (row.task?.[root.order] ?? 0) / root.summit
                fill: row.index === 0 ? Theme.accent : Theme.text
            }

            Words {
                x: parent.width - 110 - width
                height: parent.height
                font.pixelSize: 19
                text: `${((row.task?.cpu ?? 0) * 100).toFixed(1)}%`
                color: root.order === "cpu" ? Theme.text : Theme.textDim
            }

            Words {
                anchors.right: parent.right
                height: parent.height
                font.pixelSize: 19
                text: Monitor.size(row.task?.memory ?? 0)
                color: root.order === "memory" ? Theme.text : Theme.textDim
            }
        }
    }
}
