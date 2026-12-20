import QtQuick
import qs.effects
import qs.services

// A switch with a block that snaps between its ends.
Item {
    id: root

    property bool checked: false

    signal clicked

    implicitWidth: 38
    implicitHeight: 19

    // It gets longer on its way, and runs a little too far.
    Spring {
        id: knob

        target: root.checked ? 1 : 0
        stiffness: 620
        damping: 27
    }

    Item {
        id: face

        anchors.fill: parent

        Rectangle {
            anchors.fill: parent
            radius: height / 2
            color: root.checked ? Theme.text : Theme.surface
            border.width: 1
            border.color: root.checked ? Theme.text : Theme.textDim
        }

        Rectangle {
            readonly property real run: root.width - 19

            x: Math.max(3, Math.min(root.width - width - 3, 4 + run * knob.value - (width - 11) / 2))
            y: 4
            width: 11 + Math.min(9, Math.abs(knob.velocity) * 0.9) + (area.pressed ? 3 : 0)
            height: 11
            radius: 5.5
            color: root.checked ? Theme.surface : Theme.textDim
        }
    }

    Press {
        target: face
        down: area.pressed
    }

    MouseArea {
        id: area

        anchors.fill: parent
        anchors.margins: -8
        onClicked: root.clicked()
    }
}
