import QtQuick
import qs.effects
import qs.services

Rectangle {
    id: root

    property alias icon: symbol.text
    property alias filled: symbol.filled
    property alias iconSize: symbol.font.pixelSize
    property alias ink: symbol.color
    property real size: 42
    signal clicked

    implicitWidth: size
    implicitHeight: size
    radius: size / 2
    color: Theme.surfaceContainerHigh
    scale: press.value
    opacity: enabled ? 1 : 0.4

    Spring {
        id: press

        target: area.pressed ? 0.8 : area.containsMouse ? 1.08 : 1
        stiffness: 400
        damping: 14
    }

    Icon {
        id: symbol

        anchors.centerIn: parent
        font.pixelSize: 22
        rotation: press.velocity * 2
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.clicked()
    }
}
