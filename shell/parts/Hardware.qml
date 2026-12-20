import QtQuick
import qs.components
import qs.effects
import qs.services

// Load of the computer on a wall of small screens.
Part {
    id: root

    property var processor: []
    property var graphics: []
    readonly property real peak: Math.max(10240, ...Monitor.traffic)

    icon: "memory"
    Component.onCompleted: Monitor.watchers++
    Component.onDestruction: Monitor.watchers--

    Connections {
        target: Monitor

        function onStatsChanged(): void {
            root.processor = [...root.processor.slice(-39), (Monitor.cpu?.percent ?? 0) / 100];
            root.graphics = [...root.graphics.slice(-39), (Monitor.gpu?.percent ?? 0) / 100];
        }
    }

    Grid {
        x: 12
        y: 12
        columns: 2
        columnSpacing: 12

        Screen {
            title: "CPU"
            detail: `${Monitor.cpu?.percent ?? 0}%`
            values: root.processor
        }

        Screen {
            visible: Monitor.gpu !== null
            title: "GPU"
            detail: Monitor.gpu?.temperature > 0 ? `${Monitor.gpu.temperature}°` : `${Monitor.gpu?.percent ?? 0}%`
            look: "heat"
            part: (Monitor.gpu?.percent ?? 0) / 100
        }

        Screen {
            title: "RAM"
            detail: `${((Monitor.memory?.used ?? 0) / 1073741824).toFixed(1)}G`
            look: "cells"
            part: Monitor.part(Monitor.memory)
        }

        Screen {
            visible: Monitor.network !== null
            title: "Net"
            detail: Monitor.size((Monitor.network?.received ?? 0) + (Monitor.network?.sent ?? 0)).replace(/ (.)?B?$/, "$1")
            look: "columns"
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
                look: "cells"
                part: Monitor.part(entry)
            }
        }
    }

    component Screen: Item {
        id: screen

        property string title
        property string detail
        property alias look: scope.look
        property alias values: scope.values
        property alias part: scope.part

        width: 132
        height: 112

        Scope {
            id: scope

            width: parent.width
            height: 80
            length: 40
            busy: look === "heat"
            fill: look === "cells" && part > 0.9 ? Theme.error : Theme.text
        }

        HoverHandler {
            onHoveredChanged: {
                if (hovered)
                    root.waves?.spawn(screen.x + 78, screen.y + 80, 0.35, Theme.textDim);
            }
        }

        Label {
            y: 84
            width: parent.width - detail.width - 6
            text: screen.title
            color: Theme.textDim
            elide: Text.ElideRight
        }

        Label {
            id: detail

            anchors.right: parent.right
            y: 84
            text: screen.detail
        }
    }
}
