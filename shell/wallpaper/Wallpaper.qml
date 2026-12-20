import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import qs.effects
import qs.services

PanelWindow {
    id: root

    readonly property var workspace: Hyprland.monitorFor(screen)?.activeWorkspace ?? null
    readonly property bool empty: (workspace?.toplevels.values.length ?? 0) === 0
    property int last: 0

    onWorkspaceChanged: {
        const next = workspace?.id ?? last;
        if (last !== 0 && next !== last)
            backdrop.hop(next > last ? 1 : -1);
        last = next;
    }

    anchors {
        left: true
        top: true
        right: true
        bottom: true
    }
    exclusionMode: ExclusionMode.Ignore
    color: Theme.surface
    WlrLayershell.layer: WlrLayer.Background
    WlrLayershell.namespace: "chili-wallpaper"

    Tube {
        id: tube

        anchors.fill: parent
        margin: 0

        Backdrop {
            id: backdrop

            anchors.fill: parent
            // Nobody looks at it behind the windows, and it should not drain the battery.
            alive: root.empty && !Session.locked && !SystemStatus.onBattery
            gaze: hover.hovered && root.empty ? Qt.point(hover.point.position.x / width * 2 - 1, hover.point.position.y / height * 2 - 1) : Qt.point(0, 0)
        }
    }

    HoverHandler {
        id: hover
    }

    TapHandler {
        onTapped: event => {
            tube.waves.spawn(event.position.x, event.position.y, 1.2, null);
            backdrop.beat();
        }
    }
}
