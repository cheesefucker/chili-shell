import QtQuick
import qs.components
import qs.services

// Waiting: hatch that runs.
Label {
    id: root

    property int step: 0

    text: ["/  ", " / ", "  /", " / "][step]
    color: Theme.primary
    font.weight: Font.Bold

    Timer {
        interval: 140
        repeat: true
        running: root.visible
        onTriggered: root.step = (root.step + 1) % 4
    }
}
