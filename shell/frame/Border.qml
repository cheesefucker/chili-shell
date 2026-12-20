import QtQuick
import qs.services

// The border around the screen.
Item {
    id: root

    required property real leftInset
    required property real topInset
    required property real bottomInset

    readonly property size area: Qt.size(width, height)
    readonly property vector4d inner: Qt.vector4d(leftInset, topInset, width - Daemon.frameThickness, height - bottomInset)

    // The strips at the sides hold the corners.
    Side {
        id: left

        area: root.area
        inner: root.inner
        width: Math.ceil(root.leftInset + Daemon.frameRounding)
        height: root.height
    }

    Side {
        id: right

        area: root.area
        inner: root.inner
        x: root.width - width
        width: Daemon.frameThickness + Daemon.frameRounding
        height: root.height
    }

    Side {
        area: root.area
        inner: root.inner
        x: left.width
        width: root.width - left.width - right.width
        height: Math.ceil(root.topInset + 2)
    }

    Side {
        area: root.area
        inner: root.inner
        x: left.width
        y: root.height - height
        width: root.width - left.width - right.width
        height: Math.ceil(root.bottomInset + 2)
    }
}
