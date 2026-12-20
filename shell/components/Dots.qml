import QtQuick
import qs.services

// Waiting: a stick that turns.
Label {
    id: root

    property int step: 0

    text: ["|", "/", "-", "\\"][step]
    color: Theme.accent

    Timer {
        interval: 110
        repeat: true
        running: root.visible
        onTriggered: root.step = (root.step + 1) % 4
    }
}
