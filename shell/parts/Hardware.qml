import QtQuick
import qs.components
import qs.effects
import qs.services

// Load of the computer.
Part {
    id: root

    property var processor: []
    property var graphics: []

    function heat(source: var): string {
        return source?.temperature > 0 ? `${source.temperature}° ` : "";
    }

    Component.onCompleted: Monitor.watchers++
    Component.onDestruction: Monitor.watchers--

    Connections {
        target: Monitor

        function onStatsChanged(): void {
            root.processor = [...root.processor.slice(-23), (Monitor.cpu?.percent ?? 0) / 100];
            root.graphics = [...root.graphics.slice(-23), (Monitor.gpu?.percent ?? 0) / 100];
        }
    }

    Column {
        x: 20
        y: 14
        width: parent.width - 40

        Line {
            title: Tr.t("Processor")
            detail: `${root.heat(Monitor.cpu)}${Monitor.cpu?.percent ?? 0}%`

            History {
                anchors.fill: parent
                values: root.processor
                waves: root.waves
                origin: parent.place
            }
        }

        Line {
            visible: Monitor.gpu !== null
            title: Tr.t("Graphics")
            detail: `${root.heat(Monitor.gpu)}${Monitor.gpu?.percent ?? 0}%`

            History {
                anchors.fill: parent
                values: root.graphics
                waves: root.waves
                origin: parent.place
            }
        }

        Line {
            title: Tr.t("Memory")
            detail: Monitor.size(Monitor.memory?.used ?? 0)

            Meter {
                anchors.fill: parent
                part: Monitor.part(Monitor.memory)
                fill: part > 0.9 ? Theme.error : Theme.primary
                waves: root.waves
                origin: parent.place
            }
        }

        Repeater {
            // By number, so that a new answer does not make the rows anew.
            model: Math.min(2, Monitor.disks.length)

            Line {
                id: disk

                required property int index
                readonly property var entry: Monitor.disks[index] ?? null

                title: Monitor.disks.length > 1 ? entry?.path ?? "" : Tr.t("Disk")
                detail: `${Math.round(Monitor.part(entry) * 100)}%`

                Meter {
                    anchors.fill: parent
                    part: Monitor.part(disk.entry)
                    fill: part > 0.9 ? Theme.error : Theme.sun
                    waves: root.waves
                    origin: parent.place
                }
            }
        }

        Line {
            readonly property real peak: Math.max(10240, ...Monitor.traffic)

            visible: Monitor.network !== null
            title: Tr.t("Network")
            detail: Monitor.size((Monitor.network?.received ?? 0) + (Monitor.network?.sent ?? 0)) + Tr.t("/s")

            History {
                anchors.fill: parent
                values: Monitor.traffic.slice(-24).map(value => value / parent.parent.peak)
                waves: root.waves
                origin: parent.place
                fill: Theme.success
            }
        }
    }

    component Line: Item {
        id: row

        default property alias content: holder.data
        property string title
        property string detail

        width: parent.width
        height: 62

        Label {
            height: 22
            width: parent.width - detail.width - 10
            text: row.title
            elide: Text.ElideMiddle
        }

        Label {
            id: detail

            anchors.right: parent.right
            height: 22
            text: row.detail
            color: Theme.textDim
        }

        Item {
            id: holder

            // Where it is among the waves of the popup.
            readonly property point place: Qt.point(20, 14 + row.y + y)

            y: 27
            width: parent.width
            height: 22
        }
    }
}
