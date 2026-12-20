import QtQuick
import qs.effects
import qs.services

// The plate of everything that floats over the windows: a lattice and a shadow. With a title
// it has a head, and may be closed.
Item {
    id: root

    property string title
    property bool bright: false
    property bool closable: false
    property bool pinned: false
    // Space in the head for buttons, next to the cross.
    property real actions: 0
    readonly property real head: title !== "" ? 30 : 0
    readonly property real corner: Math.min(16, height / 3)

    signal closed

    // Lifts it from what is behind.
    Marks {
        readonly property real corner: root.corner
        readonly property real room: 44

        anchors.fill: parent
        anchors.margins: -room
        dot_: 1
        shader: "shade"
    }

    Marks {
        readonly property real corner: root.corner
        readonly property real time: Look.time
        readonly property real head: root.head
        readonly property real tab: name.implicitWidth + 24
        readonly property real gap: 12 + root.actions + (root.closable ? 28 : 0)
        readonly property real lit: root.bright ? 1 : 0

        anchors.fill: parent
        dot_: 1
        shader: "plate"
    }

    Words {
        id: name

        x: 14
        height: root.head
        visible: root.title !== ""
        text: root.title
        color: Theme.surface
    }

    Rectangle {
        x: parent.width - width - 7
        y: 6
        width: 26
        height: 19
        radius: 6
        visible: root.closable
        color: area.containsMouse ? Theme.error : root.pinned ? Theme.accent : Theme.low

        Icon {
            anchors.centerIn: parent
            text: "close"
            font.pixelSize: 15
            color: area.containsMouse || root.pinned ? Theme.surface : Theme.text
        }

        MouseArea {
            id: area

            anchors.fill: parent
            hoverEnabled: true
            onClicked: root.closed()
        }
    }
}
