import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.services

// Pushes windows up while it is open. The space above the keys is for key previews.
PanelWindow {
    id: root

    readonly property real headroom: 80
    required property real boardHeight

    anchors {
        left: true
        right: true
        bottom: true
    }
    implicitHeight: boardHeight + headroom
    exclusiveZone: boardHeight
    color: "transparent"
    WlrLayershell.namespace: "chili-keyboard"
    WlrLayershell.layer: WlrLayer.Overlay
    mask: Region {
        item: panel
    }

    Rectangle {
        id: panel

        property real slide: 0

        width: parent.width
        height: root.boardHeight
        y: root.headroom + root.boardHeight * slide
        color: Theme.surface

        Motion on slide {
            from: 1
            to: 0
        }

        Keyboard {
            anchors {
                fill: parent
                topMargin: 14
                bottomMargin: 16
                leftMargin: 20
                rightMargin: 20
            }
            onHideRequested: Daemon.send({
                cmd: "keyboard",
                keyboard: "hide"
            })
        }
    }
}
