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

    Tube {
        id: tube

        anchors.fill: parent
        margin: 0
        // It covers half of the screen while somebody types: only the keys move.
        alive: false

        Rectangle {
            id: panel

            width: parent.width
            height: root.boardHeight
            y: root.headroom + root.boardHeight * Math.max(0, slide.value)
            color: Theme.surface

            Rectangle {
                width: parent.width
                height: 2
                color: Theme.text
            }

            Spring {
                id: slide

                property bool born: false

                target: born ? 0 : 1
                stiffness: 190
                damping: 26
                Component.onCompleted: born = true
            }

            Keyboard {
                waves: tube.waves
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
}
