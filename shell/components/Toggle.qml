import QtQuick
import qs.effects
import qs.services

// A switch: bars when it is on, hatch when it is off, and a knob that runs between.
Item {
    id: root

    property bool checked: false
    signal clicked

    implicitWidth: 60
    implicitHeight: 28

    Spring {
        id: knob

        target: root.checked ? 1 : 0
        stiffness: 260
        damping: 16
    }

    Meter {
        id: track

        anchors.verticalCenter: parent.verticalCenter
        width: 60
        height: 16
        part: root.checked ? 1 : 0
    }

    Rectangle {
        readonly property real stretch: Math.min(12, Math.abs(knob.velocity) * 2)

        x: (root.width - 24) * knob.value - stretch / 2
        anchors.verticalCenter: parent.verticalCenter
        width: 24 + stretch
        height: 28
        radius: 10
        color: Theme.mix(Theme.surfaceContainerHighest, Theme.text, Math.max(0, Math.min(1, knob.value)))
        border.width: 3
        border.color: Theme.surface
    }

    MouseArea {
        anchors.fill: parent
        anchors.margins: -10
        onClicked: root.clicked()
    }
}
