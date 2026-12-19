pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io

Singleton {
    id: root

    property string layout
    property string keyboard

    // The on-screen keyboard is a device too, but its layout is its own business.
    function update(json: string): void {
        const physical = JSON.parse(json).keyboards.filter(k => !k.name.startsWith("hl-virtual-keyboard"));
        const current = physical.find(k => k.main) ?? physical.find(k => k.name === keyboard) ?? physical.find(k => k.layout.includes(","));
        keyboard = current?.name ?? "";
        layout = current?.layout.split(",")[current.active_layout_index]?.trim().toUpperCase() ?? "";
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
