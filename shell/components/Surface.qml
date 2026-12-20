import QtQuick
import qs.effects
import qs.services

// The plate of everything that floats over the windows: a lattice and a shadow.
Item {
    id: root

    property bool bright: false
    // Lifts it from what is behind.
    property bool raised: true
    property bool outlined: true
    property real corner: Math.min(16, height / 3)

    Marks {
        readonly property real corner: root.corner
        readonly property real room: 44

        anchors.fill: parent
        anchors.margins: -room
        dot_: 1
        shader: "shade"
        visible: root.raised
    }

    Marks {
        readonly property real corner: root.corner
        readonly property real time: visible ? Look.drift : 0
        readonly property real lit: root.bright ? 1 : 0
        // The edge of what does not float is thin.
        readonly property real edge_: !root.outlined ? -1 : root.raised ? 2 : 1

        anchors.fill: parent
        dot_: 1
        shader: "plate"
    }
}
