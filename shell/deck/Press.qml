import QtQuick
import qs.components
import qs.services

// A key with a thin edge.
Rectangle {
    id: root

    property string icon
    property string text
    property bool active: false
    readonly property color ink: active || area.pressed ? Theme.surface : Theme.text

    signal clicked

    implicitWidth: 35
    implicitHeight: 30
    opacity: enabled ? 1 : 0.35
    color: area.pressed ? Theme.accent : active ? Theme.text : area.containsMouse ? Theme.low : "transparent"
    radius: 7
    border.width: 1
    border.color: area.pressed ? Theme.accent : area.containsMouse || active ? Theme.text : Theme.low

    Icon {
        anchors.centerIn: parent
        visible: root.icon !== ""
        text: root.icon
        font.pixelSize: 23
        color: root.ink
    }

    Words {
        anchors.centerIn: parent
        visible: root.text !== ""
        text: root.text
        color: root.ink
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.clicked()
    }
}
