import QtQuick
import qs.effects
import qs.services

// A key that sinks into the plate.
Item {
    id: root

    property string text
    property string icon
    property int zoom: 1
    property bool active: false
    property color tone: Theme.text
    readonly property alias pressed: area.pressed
    readonly property alias hovered: area.containsMouse

    signal clicked

    implicitWidth: (icon !== "" ? 22 * zoom : label.implicitWidth) + 20
    implicitHeight: 30
    opacity: enabled ? 1 : 0.4

    function kick(): void {
        press.kick(16);
    }

    Spring {
        id: press

        target: area.pressed ? 1 : 0
        stiffness: 500
        damping: 16
    }

    Tone {
        x: 4
        y: 4
        width: parent.width
        height: parent.height
        fill: Theme.textDim
        visible: root.enabled
    }

    Rectangle {
        x: Math.round(Math.max(-0.5, Math.min(1.2, press.value)) * 2) * 2
        y: x
        width: parent.width
        height: parent.height
        color: root.active ? root.tone : area.containsMouse ? Theme.low : Theme.surface
        border.width: 2
        border.color: root.active ? root.tone : area.containsMouse ? Theme.text : Theme.textDim

        Icon {
            anchors.centerIn: parent
            visible: root.icon !== ""
            text: root.icon
            zoom: root.zoom
            color: root.active ? Theme.surface : Theme.text
        }

        Label {
            id: label

            anchors.centerIn: parent
            visible: root.icon === ""
            width: Math.min(implicitWidth, root.width - 12)
            text: root.text
            zoom: root.zoom
            color: root.active ? Theme.surface : Theme.text
            elide: Text.ElideRight
        }
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        onClicked: {
            press.kick(14);
            root.clicked();
        }
    }
}
