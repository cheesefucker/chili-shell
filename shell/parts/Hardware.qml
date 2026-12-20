import QtQuick
import qs.components
import qs.effects
import qs.services

// Load of the computer on a wall of small screens.
Part {
    id: root

    title: "Hardware"

    property var processor: []
    readonly property real peak: Math.max(10240, ...Monitor.traffic)

    Component.onCompleted: Monitor.watchers++
    Component.onDestruction: Monitor.watchers--

    Connections {
        target: Monitor

        function onStatsChanged(): void {
            root.processor = [...root.processor.slice(-39), (Monitor.cpu?.percent ?? 0) / 100];
        }
    }

    Grid {
        x: 15
        y: 15
        columns: 2
        columnSpacing: 15
        rowSpacing: 10

        Screen {
            title: "CPU"
            detail: `${Monitor.cpu?.percent ?? 0}%`
            values: root.processor
        }

        Screen {
            visible: Monitor.gpu !== null
            title: "GPU"
            detail: Monitor.gpu?.temperature > 0 ? `${Monitor.gpu.temperature}°` : `${Monitor.gpu?.percent ?? 0}%`
            look: 1
            part: (Monitor.gpu?.percent ?? 0) / 100
        }

        Screen {
            title: "RAM"
            detail: `${((Monitor.memory?.used ?? 0) / 1073741824).toFixed(1)}G`
            look: 2
            part: Monitor.part(Monitor.memory)
        }

        Screen {
            visible: Monitor.network !== null
            title: "Net"
            detail: Monitor.size((Monitor.network?.received ?? 0) + (Monitor.network?.sent ?? 0)).replace(/ (.)?B?$/, "$1")
            look: 3
            values: Monitor.traffic.map(amount => amount / root.peak)
        }

        Repeater {
            // By number, so that a new answer does not make the rows anew.
            model: Math.min(2, Monitor.disks.length)

            Screen {
                required property int index
                readonly property var entry: Monitor.disks[index] ?? null

                title: Monitor.disks.length > 1 ? (entry?.path ?? "").split("/").pop() || "/" : "Disk"
                detail: `${Math.round(part * 100)}%`
                look: 2
                part: Monitor.part(entry)
            }
        }
    }

    component Screen: Item {
        id: screen

        property string title
        property string detail
        property alias look: gauge.look
        property alias values: gauge.values
        property alias part: gauge.part

        width: 165
        height: 103

        Rectangle {
            width: parent.width
            height: 78
            color: Qt.darker(Theme.surface, 1.8)
            radius: 9
            border.width: 1
            border.color: over.hovered ? Theme.text : Qt.darker(Theme.textDim, 1.3)

            Scope {
                id: gauge

                anchors.fill: parent
                anchors.margins: 5
                time: root.time
                fill: look === 2 && part > 0.9 ? Theme.error : Theme.text
            }
        }

        HoverHandler {
            id: over
        }

        Words {
            y: 79
            height: 24
            width: parent.width - detail.width - 6
            text: screen.title
            color: Theme.textDim
            elide: Text.ElideRight
        }

        Words {
            id: detail

            anchors.right: parent.right
            y: 79
            height: 24
            text: screen.detail
        }
    }
}
