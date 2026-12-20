import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Widgets
import qs.components
import qs.effects
import qs.services

// Workspaces as blocks. The active one opens and shows its windows, and the light flows to it
// from the last one.
Item {
    id: root

    required property Bar bar
    required property ShellScreen screen
    readonly property int active: Hyprland.monitorFor(screen)?.activeWorkspace?.id ?? 1
    readonly property int first: Math.floor((Math.max(active, 1) - 1) / Daemon.workspaces) * Daemon.workspaces + 1
    readonly property int most: screen.height < 900 ? 2 : 4
    readonly property real cell: 40
    readonly property real gap: 6
    readonly property int windows: windowsOf(active).length
    // Room for the longest workspace, so that the rest of the bar never moves.
    readonly property real room: Daemon.workspaces * (cell + gap) + 12 + most * 30
    readonly property real start: (active - first) * (cell + gap)
    readonly property real end: start + lengthOf(active)
    property int last: active

    width: Theme.barWidth
    height: column.height + 8

    function windowsOf(id: int): var {
        return (Hyprland.workspaces.values.find(workspace => workspace.id === id)?.toplevels.values ?? []).slice(0, most);
    }

    function lengthOf(id: int): real {
        return id === active ? cell + (windows > 0 ? 4 + windows * 30 : 0) : cell;
    }

    onActiveChanged: {
        const down = active > last;
        last = active;
        head.stiffness = down ? 200 : 420;
        head.damping = down ? 20 : 30;
        tail.stiffness = down ? 420 : 200;
        tail.damping = down ? 30 : 20;
    }

    Spring {
        id: head

        target: root.start
        precision: 0.05
    }

    Spring {
        id: tail

        target: root.end
        precision: 0.05
    }

    Surface {
        x: 10
        width: 52
        height: parent.height
        corner: 14
    }

    Repeater {
        model: Daemon.workspaces

        Rectangle {
            id: frame

            required property int index
            readonly property BarItem pill: pills.itemAt(index) as BarItem
            readonly property bool full: root.windowsOf(root.first + index).length > 0

            x: 14 + (pill?.lean ?? 0)
            y: column.y + (pill?.y ?? 0)
            width: 44
            height: pill?.height ?? 0
            radius: 10
            color: pill?.hovered ? Theme.hover : full ? Theme.field : "transparent"
            border.width: 1
            border.color: pill?.hovered ? Theme.text : full ? Theme.edge : Theme.low

            // As many dots as windows.
            Row {
                x: Math.round((parent.width - width) / 2)
                y: 31
                spacing: 3
                visible: root.first + frame.index !== root.active

                Repeater {
                    model: root.windowsOf(root.first + frame.index).length

                    Rectangle {
                        width: 3
                        height: 3
                        color: Theme.accent
                    }
                }
            }
        }
    }

    Charge {
        // Thin while it runs.
        readonly property real thin: Math.min(5, Math.round(Math.abs(head.velocity) * 0.006)) * 2

        x: 14 + thin / 2
        corner: 10
        y: column.y + Math.round(Math.min(head.value, tail.value - 18) / 2) * 2
        width: 44 - thin
        height: Math.round(Math.max(18, tail.value - head.value) / 2) * 2
    }

    Column {
        id: column

        y: 4
        spacing: root.gap

        Repeater {
            id: pills

            model: Daemon.workspaces

            BarItem {
                id: pill

                required property int index
                readonly property int workspace: root.first + index
                readonly property bool current: workspace === root.active
                readonly property var windows: root.windowsOf(workspace)

                bar: root.bar
                height: length.value
                clip: length.running
                tip: windows[0]?.title ?? ""
                onClicked: Compositor.focusWorkspace(workspace)
                onTurned: step => {
                    const next = root.active - step;
                    if (next >= 1)
                        Compositor.focusWorkspace(next);
                }

                Spring {
                    id: length

                    target: root.lengthOf(pill.workspace)
                    stiffness: 240
                    damping: 20
                    precision: 0.05
                }

                Label {
                    x: pill.lean
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    height: root.cell - (pill.current || pill.windows.length === 0 ? 0 : 6)
                    text: pill.workspace
                    color: pill.current || pill.windows.length > 0 ? Theme.text : Theme.dull
                }

                Repeater {
                    model: pill.current ? pill.windows : []

                    Item {
                        id: entry

                        required property var modelData
                        required property int index

                        x: 24
                        y: root.cell + index * 30
                        width: 24
                        height: 24

                        IconImage {
                            id: image

                            anchors.fill: parent
                            source: Apps.windowIcon(entry.modelData)
                        }
                    }
                }
            }
        }
    }
}
