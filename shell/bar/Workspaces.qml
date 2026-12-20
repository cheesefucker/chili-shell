import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Widgets
import qs.components
import qs.effects
import qs.services

// Workspaces. Each shows a small map of its windows, and the active one opens and shows their
// icons. The light flows to it from the last one together with the number.
Item {
    id: root

    required property Bar bar
    required property ShellScreen screen
    readonly property int active: Hyprland.monitorFor(screen)?.activeWorkspace?.id ?? 1
    readonly property int first: Math.floor((Math.max(active, 1) - 1) / Daemon.workspaces) * Daemon.workspaces + 1
    readonly property int most: screen.height < 900 ? 2 : 4
    readonly property real cell: 30
    readonly property real open: 40
    readonly property real gap: 2
    readonly property int windows: windowsOf(active).length
    // Room for the longest workspace, so that the rest of the bar never moves.
    readonly property real room: Daemon.workspaces * (cell + gap) + open - cell + 14 + most * 30
    readonly property real start: (active - first) * (cell + gap)
    readonly property real end: start + lengthOf(active)
    property int last: active

    width: Theme.barWidth
    height: column.height + 8

    function windowsOf(id: int): var {
        return (Hyprland.workspaces.values.find(workspace => workspace.id === id)?.toplevels.values ?? []).slice(0, most);
    }

    function lengthOf(id: int): real {
        return id === active ? open + (windows > 0 ? 2 + windows * 30 : 0) : cell;
    }

    // Where the windows are. Hyprland tells only that something has changed.
    Connections {
        target: Hyprland

        function onRawEvent(event: HyprlandEvent): void {
            if (["openwindow", "closewindow", "movewindowv2", "changefloatingmode", "fullscreen", "activewindowv2"].includes(event.name))
                looking.restart();
        }
    }

    Timer {
        id: looking

        interval: 250
        running: true
        onTriggered: Hyprland.refreshToplevels()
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
                // The window that was used last is brighter.
                readonly property int newest: Math.min(...windows.map(window => window.lastIpcObject?.focusHistoryID ?? 999))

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

                Rectangle {
                    x: 14 + pill.lean
                    width: 44
                    height: parent.height
                    radius: 10
                    color: Theme.hover
                    visible: pill.hovered && !pill.current
                }

                Label {
                    x: 18 + pill.lean
                    height: root.cell
                    visible: !pill.current
                    text: pill.workspace
                    font.pixelSize: 14
                    color: pill.hovered ? Theme.text : pill.windows.length > 0 ? Theme.text : Theme.dull
                }

                // An empty one is only a line.
                Rectangle {
                    x: 32 + pill.lean
                    y: 14
                    width: 22
                    height: 2
                    visible: !pill.current && pill.windows.length === 0
                    color: pill.hovered ? Theme.textDim : Theme.low
                }

                Repeater {
                    model: pill.current ? [] : pill.windows

                    Rectangle {
                        required property var modelData
                        required property int index
                        readonly property var info: modelData.lastIpcObject
                        // Before it is known where they are, they stand side by side.
                        readonly property rect share: {
                            if (!info?.at || !info?.size)
                                return Qt.rect(index / pill.windows.length, 0, 1 / pill.windows.length, 1);
                            const left = Math.max(0, Math.min(0.9, (info.at[0] - root.screen.x) / root.screen.width));
                            const top = Math.max(0, Math.min(0.9, (info.at[1] - root.screen.y) / root.screen.height));
                            return Qt.rect(left, top, Math.min(1 - left, info.size[0] / root.screen.width), Math.min(1 - top, info.size[1] / root.screen.height));
                        }
                        readonly property real west: Math.round(share.x * 23)
                        readonly property real north: Math.round(share.y * 17)

                        x: 32 + west + pill.lean
                        y: 7 + north
                        width: Math.max(2, Math.round(share.right * 23) - west - 1)
                        height: Math.max(2, Math.round(share.bottom * 17) - north - 1)
                        // What floats is seen over the rest.
                        border.width: info?.floating ? 1 : 0
                        border.color: Theme.surface
                        color: pill.hovered ? Theme.text : (info?.focusHistoryID ?? 999) === pill.newest ? Theme.accent : Theme.textDim
                    }
                }

                Repeater {
                    model: pill.current ? pill.windows : []

                    Item {
                        id: entry

                        required property var modelData
                        required property int index

                        x: 24
                        y: root.open - 2 + index * 30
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

    Digits {
        x: 28
        y: column.y + Math.round(head.value / 2) * 2
        height: root.open
        size: 28
        text: root.active
    }
}
