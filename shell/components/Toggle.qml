import QtQuick
import qs.effects
import qs.services

// A switch with a block that runs between its ends.
Item {
    id: root

    property bool checked: false

    signal clicked

    implicitWidth: 34
    implicitHeight: 16

    Spring {
        id: knob

        target: root.checked ? 1 : 0
        stiffness: 300
        damping: 34
    }

    Rectangle {
        anchors.fill: parent
        radius: height / 2
        color: root.checked ? Theme.surface : Qt.alpha(Theme.surface, 0.35)
    }

    Rectangle {
        x: 2 + (root.width - width - 4) * Math.max(0, Math.min(1, knob.value))
        y: 2
        width: 12
        height: 12
        radius: 6
        color: root.checked ? Theme.text : Theme.surface
    }

    MouseArea {
        anchors.fill: parent
        anchors.margins: -8
        onClicked: root.clicked()
    }
}
