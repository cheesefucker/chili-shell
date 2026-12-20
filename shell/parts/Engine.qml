import QtQuick
import qs.components
import qs.effects
import qs.services


// The graphics card that the models run on.
Part {
    id: root

    readonly property var gpu: Llama.gpu
    readonly property real taken: gpu?.vramTotal ? gpu.vramUsed / gpu.vramTotal : 0

    Component.onCompleted: Llama.watchers++
    Component.onDestruction: Llama.watchers--

    Words {
        id: used

        x: 18
        y: 6
        text: Llama.gigabytes(root.gpu?.vramUsed ?? 0)
        font.pixelSize: 48
    }

    Words {
        x: used.x + used.width + 8
        y: 38
        text: `/ ${Llama.gigabytes(root.gpu?.vramTotal ?? 0)} GB`
        color: Theme.textDim
    }

    Words {
        x: parent.width - width - 18
        y: 14
        text: "Video"
    }

    Screen {
        x: 15
        y: 76
        width: parent.width - 30
        height: 92

        Scope {
            anchors.fill: parent
            look: 2
            time: root.time
            part: root.taken
        }
    }

    Column {
        x: 18
        y: 174
        width: parent.width - 36

        Pair {
            width: parent.width
            title: "Busy"
            text: `${Math.round(root.gpu?.busy ?? 0)}%`
            tone: Theme.accent
        }

        Pair {
            width: parent.width
            title: "Power"
            text: `${Math.round(root.gpu?.power ?? 0)} / ${Math.round(root.gpu?.powerCap ?? 0)} W`
        }

        Pair {
            width: parent.width
            title: "Heat"
            text: (root.gpu?.temps ?? []).map(temp => `${Math.round(temp.value)}°`).join(" ") || "–"
            bad: (root.gpu?.temps ?? []).some(temp => temp.value > 90)
        }

        Pair {
            width: parent.width
            title: "Fan"
            text: root.gpu?.fan > 0 ? `${root.gpu.fan}` : "Off"
        }

        Pair {
            width: parent.width
            title: "Did not fit"
            text: Monitor.size(root.gpu?.evicted ?? 0)
            bad: root.gpu?.evicted > 0
        }
    }
}
