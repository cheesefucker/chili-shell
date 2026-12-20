import QtQuick
import qs.effects
import qs.services

// A switch with a block that runs between its ends.
Item {
    id: root

    property bool checked: false

    signal clicked

    implicitWidth: 52
    implicitHeight: 20

    Spring {
        id: knob

        target: root.checked ? 1 : 0
        stiffness: 300
        damping: 16
    }

    Tone {
        anchors.fill: parent
        fill: root.checked ? Theme.accent : Theme.textDim
        level: 0.5
    }

    Rectangle {
        x: Math.round((root.width - width) * Math.max(0, Math.min(1, knob.value)) / 2) * 2
        width: 20 + Math.min(12, Math.round(Math.abs(knob.velocity)) * 2)
        height: parent.height
        color: root.checked ? Theme.accent : Theme.textDim
    }

    MouseArea {
        anchors.fill: parent
        anchors.margins: -8
        onClicked: root.clicked()
    }
}
