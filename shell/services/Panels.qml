pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland

// The part of the shell that is open. There is never more than one.
Singleton {
    id: root

    property string open: ""
    property string screen: ""
    // Tab of the launcher.
    property string tab: "all"

    function show(panel: string): void {
        // The clipboard and emoji are tabs of the launcher.
        const inside = ["clipboard", "emoji"].includes(panel);
        tab = inside ? panel : "all";
        screen = Hyprland.focusedMonitor?.name ?? Quickshell.screens[0].name;
        open = inside ? "launcher" : panel;
    }

    function close(): void {
        open = "";
    }

    function toggle(panel: string): void {
        const inside = ["clipboard", "emoji"].includes(panel);
        const same = open === (inside ? "launcher" : panel) && (open !== "launcher" || tab === (inside ? panel : "all"));
        if (same)
            close();
        else
            show(panel);
    }

    Connections {
        target: Daemon

        function onPanelRequested(panel: string, action: string): void {
            if (action === "toggle")
                root.toggle(panel);
            else if (action === "show")
                root.show(panel);
            else
                root.close();
        }
    }
}
