import QtQuick
import qs.services

// An icon that can be pressed, without a key around it.
Item {
    id: root

    property string icon
    property int zoom: 1
    property bool active: false
    property color ink: active ? Theme.accent : Theme.text
    property real size: 30
    readonly property alias hovered: area.containsMouse

    signal clicked

    implicitWidth: size
    implicitHeight: size
    opacity: enabled ? 1 : 0.35

    Rectangle {
        anchors.fill: parent
        radius: Theme.radius
        color: area.pressed ? Theme.pick : Theme.hover
        visible: area.containsMouse || area.pressed
    }

    Icon {
        anchors.centerIn: parent
        text: root.icon
        zoom: root.zoom
        color: root.ink
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.clicked()
    }
}
