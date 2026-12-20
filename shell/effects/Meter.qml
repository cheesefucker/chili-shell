import QtQuick
import qs.services

// A share of the whole as bars, and grey for the rest.
Marks {
    id: root

    property real part: 0
    property real extra: 0
    readonly property real level: Math.max(0, Math.min(1, first.value))
    readonly property real second: Math.max(0, Math.min(1, other_.value))
    property color other: Theme.accent

    shader: "meter"
    implicitHeight: 16

    Spring {
        id: first

        target: root.part
        stiffness: 120
        damping: 13
        precision: 0.001
    }

    Spring {
        id: other_

        target: root.extra
        stiffness: 120
        damping: 13
        precision: 0.001
    }
}
