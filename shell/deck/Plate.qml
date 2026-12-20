import QtQuick
import qs.components
import qs.effects
import qs.services

// What the instruments of the dashboard are built on: a lattice, a tab with the name, and
// what it is closed with.
Item {
    id: root

    property string title
    property bool bright: false
    property bool pinned: false
    property bool near: false
    property real time: 0
    readonly property real head: 30

    readonly property real corner: 16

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
        readonly property real time: root.time
        readonly property real head: root.head
        readonly property real tab: name.implicitWidth + 24
        readonly property real gap: 38
        readonly property real lit: root.bright ? 1 : 0

        anchors.fill: parent
        dot_: 1
        shader: "plate"
    }

    Words {
        id: name

        x: 14
        height: root.head
        text: root.title
        color: Theme.surface
    }

    Rectangle {
        x: parent.width - width - 7
        y: 6
        width: 26
        height: 19
        radius: 6
        visible: root.near || root.pinned || Daemon.tablet
        color: area.containsMouse ? Theme.error : root.pinned ? Theme.accent : Theme.low

        Icon {
            anchors.centerIn: parent
            text: "close"
            font.pixelSize: 19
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
