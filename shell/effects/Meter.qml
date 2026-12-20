import QtQuick
import qs.services

// A share of the whole as a bar code, and a second one after it.
Marks {
    id: root

    property real part: 0
    property real extra: 0
    property color other: Theme.accent
    readonly property real level: Math.max(0, Math.min(1, first.value))
    readonly property real second: extra
    readonly property real time: Look.time

    implicitHeight: 14
    shader: "code"

    Spring {
        id: first

        target: root.part
        stiffness: 200
        damping: 28
        precision: 0.001
    }
}
