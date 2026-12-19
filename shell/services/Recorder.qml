pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io

Singleton {
    id: root

    readonly property bool active: process.running
    property date started

    function toggle(): void {
        if (active) {
            // The file is finished properly only after an interrupt.
            process.signal(2);
            return;
        }
        started = new Date();
        const name = Qt.formatDateTime(started, "yyyy-MM-dd_HH-mm-ss");
        const script = 'dir="$(xdg-user-dir VIDEOS 2>/dev/null || echo "$HOME/Videos")"; mkdir -p "$dir"; exec gpu-screen-recorder -w "$1" -f 60 -a default_output -o "$dir/$2.mp4"';
        process.exec(["sh", "-c", script, "sh", Hyprland.focusedMonitor?.name ?? "screen", name]);
    }

    Process {
        id: process
    }
}
