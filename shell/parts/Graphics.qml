import QtQuick
import qs.components
import qs.effects
import qs.services


// The graphics card.
Part {
    id: root

    Component.onCompleted: Monitor.watchers++
    Component.onDestruction: Monitor.watchers--

    Words {
        x: 18
        y: 6
        text: `${Monitor.gpu?.percent ?? 0}%`
        font.pixelSize: 40
    }

    Words {
        x: 130
        y: 12
        width: parent.width - x - 18
        horizontalAlignment: Text.AlignRight
        text: Monitor.gpu?.name || "Graphics"
        elide: Text.ElideRight
    }

    Words {
        x: 130
        y: 33
        width: parent.width - x - 18
        horizontalAlignment: Text.AlignRight
        text: Monitor.gpu?.temperature ? `${Monitor.gpu.temperature}°` : ""
        font.pixelSize: 23
    }

    Pair {
        x: 18
        y: 64
        width: parent.width - 36
        title: "Video memory"
        text: `${Monitor.gigabytes(Monitor.gpu?.memory?.used ?? 0)} / ${Monitor.gigabytes(Monitor.gpu?.memory?.total ?? 0)} GB`
    }

    Meter {
        x: 18
        y: 98
        width: parent.width - 36
        height: 14
        part: Monitor.part(Monitor.gpu?.memory)
    }
}
