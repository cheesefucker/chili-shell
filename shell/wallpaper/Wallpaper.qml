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
            settle.restart();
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

        psy: 0
        anchors.fill: parent
        margin: 0
        faulty: false
        strong: 1

        Backdrop {
            id: backdrop

            anchors.fill: parent
            // Nobody looks at it behind the windows, and it should not drain the battery.
            alive: root.empty && !Session.locked && !SystemStatus.onBattery
            hand: hover.hovered && root.empty ? hover.point.position : Qt.point(-9999, -9999)
        }
    }

    // The windows of the new workspace are known a little later.
    Timer {
        id: settle

        interval: 60
        onTriggered: {
            if (!root.empty)
                return;
            backdrop.change();
            if (Look.glitches)
                backdrop.spill();
        }
    }

    Connections {
        target: Look

        function onGlitched(): void {
            // Nobody sees it behind the windows.
            if (root.empty && backdrop.watched && !Session.locked)
                backdrop.spill();
        }
    }

    HoverHandler {
        id: hover
    }

    TapHandler {
        onTapped: event => {
            if (Look.glitches)
                backdrop.touch(event.position.x, event.position.y);
            backdrop.change();
        }
    }
}
