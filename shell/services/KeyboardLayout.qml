pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io

Singleton {
    id: root

    property string layout
    property string title
    // There is something to switch to.
    property bool several: false
    property bool stale: false
    property string keyboard

    function next(): void {
        Quickshell.execDetached(["hyprctl", "switchxkblayout", keyboard, "next"]);
    }

    // The on-screen keyboard is a device too, but its layout is its own business.
    function update(json: string): void {
        const physical = JSON.parse(json).keyboards.filter(k => !k.name.startsWith("hl-virtual-keyboard"));
        const current = physical.find(k => k.main) ?? physical.find(k => k.name === keyboard) ?? physical.find(k => k.layout.includes(","));
        keyboard = current?.name ?? "";
        several = (current?.layout ?? "").includes(",");
        const code = current?.layout.split(",")[current.active_layout_index]?.trim() ?? "";
        title = ({
                us: "English",
                gb: "English",
                ru: "Russian",
                ua: "Ukrainian",
                de: "German",
                fr: "French",
                es: "Spanish"
            })[code] ?? current?.active_keymap ?? "";
        layout = code.toUpperCase();
    }

    Process {
        id: devices

        command: ["hyprctl", "devices", "-j"]
        running: true
        // A quick second change may come before the answer about the first one.
        onExited: {
            if (root.stale) {
                root.stale = false;
                running = true;
            }
        }
        stdout: StdioCollector {
            onStreamFinished: root.update(text)
        }
    }

    Connections {
        target: Hyprland

        function onRawEvent(event: HyprlandEvent): void {
            if (event.name === "activelayout" || event.name === "configreloaded") {
                root.stale = devices.running;
                devices.running = true;
            }
        }
    }
}
