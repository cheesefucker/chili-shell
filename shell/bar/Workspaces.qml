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
    readonly property real cell: 28
    readonly property real gap: 4
    readonly property int windows: windowsOf(active).length
    // Room for the longest workspace, so that the rest of the bar never moves.
    readonly property real room: Daemon.workspaces * (cell + gap) + 4 + most * 26
    readonly property real start: (active - first) * (cell + gap)
    readonly property real end: start + lengthOf(active)
    property int last: active

    width: Theme.barWidth
    height: column.height

    function windowsOf(id: int): var {
        return (Hyprland.workspaces.values.find(workspace => workspace.id === id)?.toplevels.values ?? []).slice(0, most);
    }

    function lengthOf(id: int): real {
        return id === active ? cell + (windows > 0 ? 4 + windows * 26 : 0) : cell;
    }

    onActiveChanged: {
        const down = active > last;
        last = active;
        head.stiffness = down ? 200 : 420;
        head.damping = down ? 20 : 30;
        tail.stiffness = down ? 420 : 200;
        tail.damping = down ? 30 : 20;
        bar.border.hit("left", mapToItem(bar, 0, start + cell / 2).y, 600);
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

    Repeater {
        model: Daemon.workspaces

        Tone {
            required property int index
            readonly property Item pill: pills.itemAt(index)

            x: 12 + (pill?.lean ?? 0)
            y: Math.round((pill?.y ?? 0) / 2) * 2
            width: 36
            height: Math.round((pill?.height ?? 0) / 2) * 2
            fill: Theme.textDim
            level: 0.4
            visible: (pill?.windows.length ?? 0) > 0
        }
    }

    Rectangle {
        // Thin while it runs.
        readonly property real thin: Math.min(5, Math.round(Math.abs(head.velocity) * 0.006)) * 2

        x: 10 + thin / 2
        y: Math.round(Math.min(head.value, tail.value - 18) / 2) * 2
        width: 40 - thin
        height: Math.round(Math.max(18, tail.value - head.value) / 2) * 2
        color: Theme.text
    }

    Column {
        id: column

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
                    x: 24 + pill.lean
                    height: root.cell
                    text: pill.workspace
                    color: pill.current ? Theme.surface : pill.windows.length > 0 ? Theme.text : Theme.textDim
                }

                Repeater {
                    model: pill.current ? pill.windows : []

                    Item {
                        id: entry

                        required property var modelData
                        required property int index

                        x: 19
                        y: root.cell + index * 26
                        width: 22
                        height: 22

                        IconImage {
                            id: image

                            anchors.fill: parent
                            source: Apps.windowIcon(entry.modelData)
                        }

                        Cover {
                            anchors.fill: parent
                            picture: image
                        }
                    }
                }
            }
        }
    }
}
