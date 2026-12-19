pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io

Singleton {
    id: root

    property string layout

    function update(json: string): void {
        const keyboard = JSON.parse(json).keyboards.find(k => k.main);
        layout = keyboard?.layout.split(",")[keyboard.active_layout_index]?.trim().toUpperCase() ?? "";
    }

    Process {
        id: devices

        command: ["hyprctl", "devices", "-j"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: root.update(text)
        }
    }

    Connections {
        target: Hyprland

        function onRawEvent(event: HyprlandEvent): void {
            if (event.name === "activelayout" || event.name === "configreloaded")
                devices.running = true;
        }
    }
}
