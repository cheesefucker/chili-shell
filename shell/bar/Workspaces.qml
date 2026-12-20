import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Widgets
import qs.components
import qs.effects
import qs.services

// Workspaces as pills. The active one opens and shows its windows, and the light flows to it
// from the last one.
Item {
    id: root

    required property Bar bar
    required property ShellScreen screen
    readonly property int active: Hyprland.monitorFor(screen)?.activeWorkspace?.id ?? 1
    readonly property int first: Math.floor((Math.max(active, 1) - 1) / Daemon.workspaces) * Daemon.workspaces + 1
    readonly property int most: screen.height < 900 ? 2 : 4
    readonly property real cell: 36
    readonly property real gap: 6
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

        Rectangle {
            required property int index
            readonly property Item pill: pills.itemAt(index)
            readonly property bool occupied: (pill?.windows.length ?? 0) > 0

            anchors.horizontalCenter: parent.horizontalCenter
            anchors.horizontalCenterOffset: (pill?.near ?? 0) * 7
            y: (pill?.y ?? 0) + ((pill?.height ?? 0) - height) / 2
            width: 44 * (pill?.grown ?? 1)
            height: (pill?.height ?? 0) * (pill?.grown ?? 1)
            radius: 14
            color: Theme.surfaceContainerHigh
            visible: occupied
        }
    }

    Rectangle {
        readonly property real middle: root.bar.near(root.y + (head.value + tail.value) / 2)

        // Thin while it runs.
        width: (44 - Math.min(14, Math.abs(head.velocity) * 0.012)) * (1 + middle * 0.1)
        x: (parent.width - width) / 2 + middle * 7
        y: Math.min(head.value, tail.value - 18)
        height: Math.max(18, tail.value - head.value)
        radius: 16
        color: Theme.primary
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
                grows: 0.1
                height: length.value
                clip: length.running
                tip: `${Tr.t("Workspace")} ${workspace}, ${windows.length > 0 ? Tr.count(windows.length, ["window", "windows"], ["окно", "окна", "окон"]) : Tr.t("empty")}`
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

                Column {
                    x: pill.near * 7
                    width: parent.width
                    scale: pill.grown

                    Label {
                        width: parent.width
                        height: root.cell
                        horizontalAlignment: Text.AlignHCenter
                        text: pill.workspace
                        font.weight: Font.Bold
                        color: pill.current ? Theme.surface : pill.windows.length > 0 ? Theme.text : Theme.hatch

                        Behavior on color {
                            ColorAnimation {
                                duration: Theme.durationShort
                            }
                        }
                    }

                    Repeater {
                        model: pill.current ? pill.windows : []

                        Item {
                            id: icon

                            required property var modelData
                            required property int index

                            width: parent.width
                            height: 26
                            scale: pop.value

                            Spring {
                                id: pop

                                property bool born: false

                                target: born ? 1 : 0
                                stiffness: 260 - icon.index * 40
                                damping: 14
                                Component.onCompleted: born = true
                            }

                            IconImage {
                                anchors.horizontalCenter: parent.horizontalCenter
                                implicitSize: 20
                                source: Apps.windowIcon(icon.modelData)
                            }
                        }
                    }
                }
            }
        }
    }
}
