import QtQuick
import Quickshell
import Quickshell.Hyprland
import qs.effects
import qs.services

// All workspaces with their windows. Windows can be dragged between them.
Item {
    id: root

    required property ShellScreen screen
    readonly property var monitor: Hyprland.monitorFor(screen)
    readonly property int active: monitor?.activeWorkspace?.id ?? 1
    // The last one is always empty, as a place for something new.
    readonly property int count: {
        const used = Hyprland.workspaces.values.filter(w => w.id > 0 && (w.toplevels.values.length > 0 || w.active)).map(w => w.id);
        return Math.max(Daemon.workspaces, ...used.map(id => id + 1));
    }
    property int current: active
    // The workspace under a dragged window.
    property int hovered: 0

    readonly property real gap: 26
    readonly property real ratio: screen.width / screen.height
    // Picks the number of columns that gives the biggest cards.
    readonly property int columns: {
        let best = 1;
        let size = 0;
        for (let columns = 1; columns <= count; columns++) {
            const card = cardWidth(columns);
            if (card > size) {
                best = columns;
                size = card;
            }
        }
        return best;
    }
    readonly property real cellWidth: Math.floor(cardWidth(columns))
    readonly property real cellHeight: Math.floor(cellWidth / ratio)

    function cardWidth(columns: int): real {
        const rows = Math.ceil(count / columns);
        const wide = (width - 80 - (columns - 1) * gap) / columns;
        const high = (height - 80 - (rows - 1) * gap) / rows;
        return Math.min(wide, high * ratio);
    }

    function open(id: int): void {
        Panels.close();
        Compositor.focusWorkspace(id);
    }

    // The workspace under a point, or zero.
    function workspaceAt(x: real, y: real): int {
        for (let i = 0; i < cards.count; i++) {
            const card = cards.itemAt(i);
            const inside = card.mapFromItem(root, x, y);
            if (card.contains(inside))
                return card.workspace;
        }
        return 0;
    }

    focus: true
    Component.onCompleted: {
        Hyprland.refreshToplevels();
        Hyprland.refreshMonitors();
    }
    Keys.onPressed: event => {
        const steps = {
            [Qt.Key_Left]: -1,
            [Qt.Key_Right]: 1,
            [Qt.Key_Up]: -columns,
            [Qt.Key_Down]: columns,
            [Qt.Key_Tab]: 1,
            [Qt.Key_Backtab]: -1
        };
        if (steps[event.key] !== undefined) {
            const next = current + steps[event.key];
            if (next >= 1 && next <= count)
                current = next;
        } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            open(current);
        } else if (event.key >= Qt.Key_1 && event.key <= Qt.Key_9) {
            open(event.key - Qt.Key_0);
        } else {
            return;
        }
        event.accepted = true;
    }

    // The layout may still be changing when the overview opens.
    Timer {
        interval: 400
        running: true
        onTriggered: Hyprland.refreshToplevels()
    }

    // New windows have no geometry until they are asked for.
    Connections {
        target: Hyprland

        function onRawEvent(event: HyprlandEvent): void {
            if (["openwindow", "closewindow", "movewindowv2", "fullscreen", "changefloatingmode"].includes(event.name))
                Hyprland.refreshToplevels();
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.surface
        opacity: 0.8
    }

    MouseArea {
        anchors.fill: parent
        onClicked: Panels.close()
    }

    // The light flows behind the cards to the chosen one.
    Rectangle {
        id: light

        readonly property Item card: {
            cards.count;
            return cards.itemAt(root.current - 1);
        }

        x: Math.round(grid.x + across.value) - 6
        y: Math.round(grid.y + down.value) - 6
        width: root.cellWidth + 12 + Math.min(60, Math.abs(across.velocity) * 0.03)
        height: root.cellHeight + 12 - Math.min(40, Math.abs(across.velocity) * 0.02)
        radius: 17
        color: Qt.alpha(Theme.textDim, 0.45)
        border.width: 2
        border.color: Theme.text

        Spring {
            id: across

            target: light.card?.x ?? 0
            stiffness: 260
            damping: 22
            precision: 0.05
        }

        Spring {
            id: down

            target: light.card?.y ?? 0
            stiffness: 260
            damping: 22
            precision: 0.05
        }
    }

    Grid {
        id: grid

        anchors.centerIn: parent
        columns: root.columns
        spacing: root.gap

        Repeater {
            id: cards

            model: root.count

            WorkspaceCard {
                required property int index

                width: root.cellWidth
                height: root.cellHeight
                workspace: index + 1
                overview: root
            }
        }
    }
}
