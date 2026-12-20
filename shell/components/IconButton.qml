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

    signal clicked

    implicitWidth: size
    implicitHeight: size
    opacity: enabled ? 1 : 0.4

    Spring {
        id: press

        target: area.pressed ? 1 : 0
        stiffness: 500
        damping: 14
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.low
        visible: area.containsMouse
    }

    Icon {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: Math.round(press.value * 2) * 2
        text: root.icon
        zoom: root.zoom
        color: root.ink
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        onClicked: {
            press.kick(12);
            root.clicked();
        }
    }
}
