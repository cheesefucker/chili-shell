import QtQuick
import qs.services

// The border around the screen. It is one rectangle with an oversized border whose
// inner edge is the visible contour, so moving an edge needs no new geometry.
Item {
    id: root

    required property real leftInset
    required property real topInset
    readonly property int overflow: 160

    Rectangle {
        x: root.leftInset - root.overflow
        y: root.topInset - root.overflow
        width: root.width - root.leftInset - Daemon.frameThickness + 2 * root.overflow
        height: root.height - root.topInset - Daemon.frameThickness + 2 * root.overflow
        radius: root.overflow + Daemon.frameRounding
        color: "transparent"
        border.width: root.overflow
        border.color: Theme.surface
    }
}
