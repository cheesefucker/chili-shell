import QtQuick
import qs.services

// A share of the whole as a bar of marks, and a second one after it.
Marks {
    id: root

    property real part: 0
    property real extra: 0
    property color other: Theme.accent
    readonly property real level: Math.max(0, Math.min(1, Look.motion ? first.value : part))
    readonly property real second: extra
    readonly property real time: visible ? Look.drift : 0

    implicitHeight: 14
    shader: "code"

    Spring {
        id: first

        // Short, because there are many of them, and they get a new value every second.
        target: Look.motion ? root.part : 0
        stiffness: 420
        damping: 40
        precision: 0.006
    }
}
