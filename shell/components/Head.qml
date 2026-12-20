import QtQuick
import qs.services

// The head of a node: its name, and what it is closed with.
Item {
    id: root

    property string title
    property bool pinned: false
    // The pointer is on the popup.
    property bool near: false

    signal closed

    height: 26

    Label {
        x: 10
        height: parent.height
        text: root.title.toUpperCase()
        font.letterSpacing: 1
        color: Theme.surface
    }

    Icon {
        anchors.right: parent.right
        width: 28
        height: parent.height
        visible: root.near || root.pinned || Daemon.tablet
        text: "close"
        color: Theme.surface
        font.pixelSize: 15
        opacity: area.containsMouse ? 1 : 0.7

        MouseArea {
            id: area

            anchors.fill: parent
            hoverEnabled: true
            onClicked: root.closed()
        }
    }
}
