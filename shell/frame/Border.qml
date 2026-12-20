import QtQuick
import qs.services

// The border around the screen. Whatever comes out of it makes its edges swing, and the left
// one bends to the pointer.
Item {
    id: root

    required property real leftInset
    required property real topInset
    required property real bottomInset
    property real leftAt: 0
    property real leftPull: 0

    readonly property size area: Qt.size(width, height)
    readonly property vector4d inner: Qt.vector4d(leftInset, topInset, width - Daemon.frameThickness, height - bottomInset)

    function hit(edge: string, at: real, power: real): void {
        const side = {
            left: left,
            right: right,
            top: top,
            bottom: bottom
        }[edge];
        side?.hit(at, power);
    }

    // The strips at the sides hold the corners.
    Side {
        id: left

        area: root.area
        inner: root.inner
        vertical: true
        at: root.leftAt
        pull: root.leftPull
        width: Math.ceil(root.leftInset + Math.max(Daemon.frameRounding, most + 2))
        height: root.height
    }

    Side {
        id: right

        area: root.area
        inner: root.inner
        vertical: true
        x: root.width - width
        width: Math.ceil(Daemon.frameThickness + Math.max(Daemon.frameRounding, most + 2))
        height: root.height
    }

    Side {
        id: top

        area: root.area
        inner: root.inner
        x: left.width
        width: root.width - left.width - right.width
        height: Math.ceil(root.topInset + most + 2)
    }

    Side {
        id: bottom

        area: root.area
        inner: root.inner
        x: left.width
        y: root.height - height
        width: root.width - left.width - right.width
        height: Math.ceil(root.bottomInset + most + 2)
    }
}
