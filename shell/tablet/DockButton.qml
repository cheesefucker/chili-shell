import QtQuick
import qs.components
import qs.services

Rectangle {
    id: root

    property alias icon: symbol.text
    signal clicked

    implicitWidth: Theme.touchTarget
    implicitHeight: Theme.touchTarget
    radius: 20
    color: Theme.secondaryContainer
    scale: area.pressed ? 0.92 : 1

    Behavior on scale {
        NumberAnimation {
            duration: 100
        }
    }

    Icon {
        id: symbol

        anchors.centerIn: parent
        color: Theme.secondaryContainerText
        font.pixelSize: 30
    }

    MouseArea {
        id: area

        anchors.fill: parent
        onClicked: root.clicked()
    }
}
