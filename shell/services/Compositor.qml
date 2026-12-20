pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io

// Hyprland commands, which are written differently for Lua and the old config.
Singleton {
    id: root

    // The content goes with the fingers on a touchpad.
    property bool naturalScroll: true

    function run(lua: string, legacy: string): void {
        Hyprland.dispatch(Hyprland.usingLua ? `hl.dsp.${lua}` : legacy);
    }

    function focusWorkspace(id: string): void {
        run(`focus({ workspace = "${id}" })`, `workspace ${id}`);
    }

    // Also goes to its workspace. The address is without 0x.
    function focusWindow(address: string): void {
        run(`focus({ window = "address:0x${address}" })`, `focuswindow address:0x${address}`);
    }

    // Asks for the windows as they are now, which the known ones may be behind of.
    function askWindows(then: var): void {
        asking.then = then;
        asking.running = true;
    }

    Process {
        id: asking

        property var then: null

        command: ["hyprctl", "clients", "-j"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    asking.then?.(JSON.parse(text));
                } catch (error) {
                    console.warn(`clients: ${error.message}`);
                }
            }
        }
    }

    // The special workspace that is open on a monitor, without the prefix, or nothing.
    function special(monitor: var): string {
        return (monitor?.lastIpcObject?.specialWorkspace?.name ?? "").replace("special:", "");
    }

    function toggleSpecial(name: string): void {
        run(`workspace.toggle_special("${name}")`, `togglespecialworkspace ${name}`);
    }

    Connections {
        target: Hyprland

        function onRawEvent(event: HyprlandEvent): void {
            if (event.name === "activespecial")
                Hyprland.refreshMonitors();
            else if (event.name === "configreloaded")
                scrolling.running = true;
        }
    }

    Process {
        id: scrolling

        command: ["hyprctl", "getoption", "input:touchpad:natural_scroll", "-j"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const option = JSON.parse(text);
                    root.naturalScroll = !!(option.bool ?? option.int);
                } catch (error) {
                    console.warn(`natural_scroll: ${error.message}`);
                }
            }
        }
    }

    // When a panel gives the keyboard back, Hyprland returns to the last window and to its
    // workspace. What has to be in front after that is asked for a little later.
    function afterPanel(action: var): void {
        later.action = action;
        later.restart();
    }

    Timer {
        id: later

        property var action: null

        interval: 70
        onTriggered: {
            const run = action;
            action = null;
            run?.();
        }
    }

    function moveWindow(address: string, workspace: string): void {
        run(`window.move({ window = "address:0x${address}", workspace = "${workspace}", follow = false })`, `movetoworkspacesilent ${workspace},address:0x${address}`);
    }

    // The key that browsers and file managers know.
    function back(): void {
        run(`send_shortcut({ mods = "", key = "XF86Back", window = "activewindow" })`, "sendshortcut ,XF86Back,activewindow");
    }

    function setScreens(on: bool): void {
        run(`dpms({ action = "${on ? "enable" : "disable"}" })`, `dpms ${on ? "on" : "off"}`);
    }

    function exit(): void {
        run("exit()", "exit");
    }
}
