import QtQuick
import qs.services

// The plate of everything that floats over the windows. With a head it is a node.
Rectangle {
    id: root

    property bool bright: false
    property real head: 0
    property color tone: Theme.pick

    // The colour of the corners, and what is told about the target while it is held.
    property color spot: Theme.pick
    property string note

    color: Theme.node
    border.width: 1
    border.color: bright ? spot : Theme.edge

    Rectangle {
        x: 1
        y: 1
        width: parent.width - 2
        height: root.head - 1
        visible: root.head > 0
        color: root.tone
    }

    Brackets {
        tone: root.bright ? Theme.text : root.spot
    }

    Label {
        x: parent.width - width
        y: parent.height + 6
        visible: root.bright && root.note !== ""
        text: root.note
        font.pixelSize: 10
        color: root.spot
    }
}
