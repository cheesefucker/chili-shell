import QtQuick
import qs.effects
import qs.services

// A key with a thin edge.
Rectangle {
    id: root

    property string text
    property string icon
    property int zoom: 1
    property bool active: false
    property color tone: Theme.text
    readonly property alias pressed: area.pressed
    readonly property alias hovered: area.containsMouse
    readonly property color ink: active || pressed ? Theme.surface : Theme.text

    signal clicked

    implicitWidth: (icon !== "" ? 22 * zoom : label.implicitWidth) + 24
    implicitHeight: 32
    opacity: enabled ? 1 : 0.35
    radius: Theme.radius
    color: pressed ? Theme.accent : active ? tone : hovered ? Theme.hover : "transparent"
    border.width: 1
    border.color: pressed ? Theme.accent : hovered || active ? Theme.text : Theme.edge

    Icon {
        id: sign

        anchors.centerIn: parent
        visible: root.icon !== ""
        text: root.icon
        zoom: root.zoom
        color: root.ink
    }

    Words {
        id: label

        anchors.centerIn: parent
        visible: root.icon === ""
        width: Math.min(implicitWidth, root.width - 12)
        text: root.text
        zoom: root.zoom
        color: root.ink
        elide: Text.ElideRight
    }

    Press {
        target: root.icon !== "" ? sign : label
        down: area.pressed
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.clicked()
    }
}
