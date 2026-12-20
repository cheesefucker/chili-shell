import QtQuick
import qs.effects
import qs.services

// A switch with a block that runs between its ends.
Item {
    id: root

    property bool checked: false

    signal clicked

    implicitWidth: 38
    implicitHeight: 19

    Spring {
        id: knob

        target: root.checked ? 1 : 0
        stiffness: 300
        damping: 34
    }

    Rectangle {
        anchors.fill: parent
        radius: height / 2
        color: root.checked ? Theme.text : Theme.surface
        border.width: 1
        border.color: root.checked ? Theme.text : Theme.textDim
    }

    Rectangle {
        x: 4 + (root.width - width - 8) * Math.max(0, Math.min(1, knob.value))
        y: 4
        width: 11
        height: 11
        radius: 5.5
        color: root.checked ? Theme.surface : Theme.textDim
    }

    MouseArea {
        anchors.fill: parent
        anchors.margins: -8
        onClicked: root.clicked()
    }
}
