import QtQuick
import qs.effects
import qs.services

// The plate of everything that floats over the windows.
Item {
    id: root

    property bool raised: true
    property bool lit: false
    property alias head: plate.head
    property alias tab: plate.tab
    property alias gap: plate.gap

    Tone {
        visible: root.raised
        x: 6
        y: 6
        width: parent.width
        height: parent.height
        fill: Theme.surface
        level: 0.7
    }

    Marks {
        id: plate

        // The height of the head, the width of its tab, and the room that it leaves at the right.
        property real head: 0
        property real tab: 0
        property real gap: 0
        readonly property real lit: root.lit ? 1 : 0

        anchors.fill: parent
        shader: "plate"
    }
}
