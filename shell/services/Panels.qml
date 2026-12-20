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
    // Tab of the dashboard.
    property string page: "overview"
    // The panel was opened by the pointer, and goes away after it.
    property bool hovering: false
    // The pointer is on an edge that opens a panel.
    property bool edgeHovered: false
    readonly property alias justClosed: closing.running

    onOpenChanged: {
        if (open === "")
            closing.restart();
        Daemon.send({
            cmd: "shown",
            shown: open !== ""
        });
    }

    Timer {
        id: closing

        interval: 500
    }

    // A panel that is being pulled out by a finger, from 0 to 1.
    property string pulled: ""
    property string pulledScreen: ""
    property real pull: 0

    function drag(panel: string, name: string, amount: real): void {
        pulledScreen = name;
        pull = Math.max(0, Math.min(1, amount));
        pulled = panel;
    }

    // Lets the panel go: it opens, or slides back.
    function drop(enough: bool): void {
        const panel = pulled;
        if (panel === "")
            return;
        if (enough) {
            tab = "all";
            hovering = false;
            screen = pulledScreen;
            open = panel;
        }
        pulled = "";
    }

    function show(panel: string): void {
        // The clipboard and emoji are tabs of the launcher.
        const inside = ["clipboard", "emoji"].includes(panel);
        tab = inside ? panel : "all";
        hovering = false;
        screen = Hyprland.focusedMonitor?.name ?? Quickshell.screens[0].name;
        open = inside ? "launcher" : panel;
    }

    function hover(panel: string, name: string): void {
        if (open !== "" || pulled !== "")
            return;
        tab = "all";
        screen = name;
        hovering = true;
        open = panel;
    }

    // Keeps a panel that was opened by the pointer until it is closed.
    function hold(): void {
        hovering = false;
    }

    function close(): void {
        open = "";
        hovering = false;
    }

    function partOpen(name: string): bool {
        return false;
    }

    function part(name: string): void {
        const pages = {
            clock: "overview",
            calendar: "overview",
            player: "player",
            hardware: "resources",
            models: "models"
        };
        if (pages[name]) {
            page = pages[name];
            toggle("dashboard");
        } else {
            toggle("control");
        }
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
