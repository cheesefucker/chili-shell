import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Hyprland
import qs.components
import qs.services

Group {
    id: root

    required property ShellScreen screen
    readonly property int active: Hyprland.monitorFor(screen)?.activeWorkspace?.id ?? 1
    readonly property int first: Math.floor((Math.max(active, 1) - 1) / Daemon.workspaces) * Daemon.workspaces + 1

    padding: 6
    spacing: 4

    function focus(id: int): void {
        Hyprland.dispatch(Hyprland.usingLua ? `hl.dsp.focus({ workspace = "${id}" })` : `workspace ${id}`);
    }

    WheelHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => {
            const next = root.active + (event.angleDelta.y < 0 ? 1 : -1);
            if (Math.abs(event.angleDelta.y) >= 120 && next >= 1)
                root.focus(next);
        }
    }

    Repeater {
        model: Daemon.workspaces

        Rectangle {
            id: cell

            required property int index
            readonly property int workspace: root.first + index
            readonly property bool current: workspace === root.active
            readonly property bool occupied: Hyprland.workspaces.values.some(w => w.id === workspace && w.toplevels.values.length > 0)

            Layout.alignment: Qt.AlignHCenter
            implicitWidth: 32
            implicitHeight: current ? 48 : 32
            radius: 16
            color: current ? Theme.primary : "transparent"

            Behavior on implicitHeight {
                Motion {
                    duration: Theme.durationShort
                }
            }
            Behavior on color {
                ColorAnimation {
                    duration: Theme.durationShort
                }
            }

            Label {
                anchors.centerIn: parent
                text: cell.workspace
                font.pixelSize: 13
                color: cell.current ? Theme.primaryText : Theme.textDim
                opacity: cell.current || cell.occupied ? 1 : 0.45
            }

            MouseArea {
                anchors.fill: parent
                onClicked: root.focus(cell.workspace)
            }
        }
    }
}
