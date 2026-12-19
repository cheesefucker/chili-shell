import QtQuick
import qs.services

// A panel that grows out of the bottom border.
Rectangle {
    topLeftRadius: 32
    topRightRadius: 32
    color: Theme.surface

    Fillet {
        x: -width
        y: parent.height - Daemon.frameThickness - height
    }

    Fillet {
        x: parent.width
        y: parent.height - Daemon.frameThickness - height
        rotation: 90
    }
}
