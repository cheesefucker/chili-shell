import QtQuick
import qs.effects
import qs.services

// An icon that can be pressed, without a key around it.
Item {
    id: root

    property string icon
    property int zoom: 1
    property bool active: false
    property color ink: active ? Theme.accent : Theme.text
    property real size: 30
    // It lies on a pattern.
    property bool backed: false

    signal clicked

    implicitWidth: size
    implicitHeight: size
    opacity: enabled ? 1 : 0.35

    Rectangle {
        anchors.fill: parent
        radius: Math.min(Theme.radius, height / 3)
        color: area.pressed ? Theme.accent : area.containsMouse ? Theme.hover : Theme.surface
        visible: area.containsMouse || root.backed
    }

    Icon {
        id: sign

        anchors.centerIn: parent
        text: root.icon
        zoom: root.zoom
        color: root.ink
    }

    Press {
        target: sign
        down: area.pressed
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.clicked()
    }
}
