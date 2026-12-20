import QtQuick
import qs.components
import qs.effects
import qs.services

// A button of the bar that is filled with its value from below.
BarItem {
    id: root

    property string icon
    property real level: 0
    property color tone: Theme.textDim
    property bool active: false
    property real size: 40
    // Moves the icon, like a bell.
    property real shake: 0

    Spring {
        id: lit

        target: root.active ? 1 : 0
        stiffness: 260
        damping: 14
    }

    Spring {
        id: depth

        target: Math.max(0, Math.min(1, root.level))
        stiffness: 110
        damping: 11
        precision: 0.001
    }

    Rectangle {
        anchors.verticalCenter: parent.verticalCenter
        width: Math.round(lit.value * 2) * 2
        height: 22
        color: Theme.accent
    }

    Item {
        id: plate

        anchors.centerIn: parent
        anchors.horizontalCenterOffset: root.lean
        width: 40
        height: Math.round((root.size - 4) / 2) * 2

        Rectangle {
            anchors.centerIn: parent
            width: parent.width
            height: Math.round(parent.height / 2 * Math.max(0, Math.min(1, lit.value))) * 2
            color: Theme.low
        }

        Tone {
            anchors.bottom: parent.bottom
            width: parent.width
            height: Math.round(parent.height * Math.max(0, Math.min(1, depth.value)) / 2) * 2
            visible: height > 0
            fill: root.tone
            level: 0.55
        }

        Icon {
            id: picture

            anchors.centerIn: parent
            anchors.horizontalCenterOffset: root.shake
            text: root.icon
            color: root.hovered ? Theme.accent : Theme.text
            // Stands out of the dots around it.
            style: Text.Outline
            styleColor: Theme.surface
        }
    }
}
