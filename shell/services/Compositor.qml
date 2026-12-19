pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland

// Hyprland commands, which are written differently for Lua and the old config.
Singleton {
    id: root

    function run(lua: string, legacy: string): void {
        Hyprland.dispatch(Hyprland.usingLua ? `hl.dsp.${lua}` : legacy);
    }

    function focusWorkspace(id: string): void {
        run(`focus({ workspace = "${id}" })`, `workspace ${id}`);
    }

    function moveWindow(address: string, workspace: int): void {
        run(`window.move({ window = "address:0x${address}", workspace = "${workspace}", follow = false })`, `movetoworkspacesilent ${workspace},address:0x${address}`);
    }

    function setScreens(on: bool): void {
        run(`dpms({ action = "${on ? "enable" : "disable"}" })`, `dpms ${on ? "on" : "off"}`);
    }

    function exit(): void {
        run("exit()", "exit");
    }
}
