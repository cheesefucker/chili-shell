import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.effects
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

        width: parent.width
        height: root.boardHeight
        y: root.headroom + root.boardHeight * Math.max(0, slide.value)
        color: Theme.surface

        Spring {
            id: slide

            property bool born: false

            target: born ? 0 : 1
            stiffness: 190
            damping: 26
            Component.onCompleted: born = true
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
