import QtQuick
import Quickshell.Widgets
import qs.effects
import qs.services

// The icon of an app in the colours of the screen, or a symbol instead of it.
Item {
    id: root

    property string image
    property string icon
    property color ink: Theme.text
    property bool plate: false
    property real size: 32

    implicitWidth: size
    implicitHeight: size

    IconImage {
        id: picture

        anchors.fill: parent
        source: root.image
        asynchronous: true
        visible: root.image !== ""
    }

    Cover {
        anchors.fill: parent
        dot_: 1
        tone: 0.2
        picture: picture
        visible: root.image !== ""
    }

    Icon {
        anchors.centerIn: parent
        visible: root.image === ""
        text: root.icon
        zoom: root.size >= 60 ? 2 : 1
        color: root.ink
    }
}
