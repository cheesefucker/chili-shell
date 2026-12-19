import QtQuick
import qs.services

// The border around the screen. It is one rectangle with an oversized border whose
// inner edge is the visible contour, so moving an edge needs no new geometry.
Item {
    id: root

    required property real leftInset
    required property real topInset
    required property real bottomInset
    readonly property int overflow: 640

    Rectangle {
        x: root.leftInset - root.overflow
        y: root.topInset - root.overflow
        width: root.width - root.leftInset - Daemon.frameThickness + 2 * root.overflow
        height: root.height - root.topInset - root.bottomInset + 2 * root.overflow
        radius: root.overflow + Daemon.frameRounding
        color: "transparent"
        border.width: root.overflow
        border.color: Theme.surface
    }
}
