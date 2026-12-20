import QtQuick
import qs.services

// A share of the whole, and a second one after it.
Rectangle {
    id: root

    property real part: 0
    property real extra: 0
    property color fill: Theme.pick
    property color other: Theme.accent

    implicitHeight: 6
    radius: Math.min(Theme.radius, height / 2)
    color: Theme.field

    Spring {
        id: first

        target: root.part
        stiffness: 200
        damping: 28
        precision: 0.001
    }

    Spring {
        id: second

        target: root.part + root.extra
        stiffness: 200
        damping: 28
        precision: 0.001
    }

    Rectangle {
        width: parent.width * Math.max(0, Math.min(1, second.value))
        height: parent.height
        radius: parent.radius
        color: root.other
        visible: root.extra > 0
    }

    Rectangle {
        width: parent.width * Math.max(0, Math.min(1, first.value))
        height: parent.height
        radius: parent.radius
        color: root.fill
    }
}
