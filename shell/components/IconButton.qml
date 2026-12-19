import QtQuick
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
    scale: area.pressed ? 0.92 : 1
    opacity: enabled ? 1 : 0.4

    Behavior on scale {
        NumberAnimation {
            duration: 100
        }
    }

    Icon {
        id: symbol

        anchors.centerIn: parent
        font.pixelSize: 22
    }

    MouseArea {
        id: area

        anchors.fill: parent
        onClicked: root.clicked()
    }
}
