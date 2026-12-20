import QtQuick
import qs.services

// A flat key. It lights up under the pointer.
Rectangle {
    id: root

    property string text
    property string icon
    property int zoom: 1
    property bool active: false
    property color tone: Theme.pick
    readonly property alias pressed: area.pressed
    readonly property alias hovered: area.containsMouse

    signal clicked

    implicitWidth: (icon !== "" ? 22 * zoom : label.implicitWidth) + 20
    implicitHeight: 30
    opacity: enabled ? 1 : 0.35
    radius: Theme.radius
    color: pressed ? Theme.edge : active ? (hovered ? Qt.lighter(tone, 1.15) : tone) : hovered ? Theme.hover : Theme.field

    Icon {
        anchors.centerIn: parent
        visible: root.icon !== ""
        text: root.icon
        zoom: root.zoom
        color: Theme.text
    }

    Label {
        id: label

        anchors.centerIn: parent
        visible: root.icon === ""
        width: Math.min(implicitWidth, root.width - 12)
        text: root.text
        zoom: root.zoom
        color: Theme.text
        elide: Text.ElideRight
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.clicked()
    }
}
