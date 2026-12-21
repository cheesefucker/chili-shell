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

    // The compositor finds out what is under the pointer only when it moves. What has come under
    // a pointer that stands still, without a click, gets its scrolling and its keys once the
    // pointer is moved to where it already is.
    function stirPointer(): void {
        if (Hyprland.usingLua)
            Hyprland.dispatch("hl.dsp.cursor.move({ x = hl.get_cursor_pos().x, y = hl.get_cursor_pos().y })");
        else
            stirring.running = true;
    }

    Process {
        id: stirring

        command: ["hyprctl", "cursorpos"]
        stdout: StdioCollector {
            onStreamFinished: {
                const at = text.trim().split(/,\s*/);
                if (at.length === 2)
                    Hyprland.dispatch(`movecursor ${at[0]} ${at[1]}`);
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
            else if (event.name === "configreloaded") {
                scrolling.running = true;
                root.still();
                // A reload takes the edges back to what the config says.
                if (root.dressing)
                    dressing_.restart();
            }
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

    // Windows wear the edge of the plates: the bright one is that of a plate that is lit. Hyprland
    // draws it outside of the corner of the window, so that corner is smaller by its width.
    readonly property string edgeLook: {
        const hex = colour => colour.toString().slice(1, 7);
        return [hex(Theme.text), hex(Theme.mix(Theme.textDim, Theme.text, 0.25)), Theme.edgeWidth, Math.max(0, Theme.corner - Theme.edgeWidth)].join(" ");
    }
    readonly property bool dressing: Daemon.connected && (Daemon.config.frame?.windows ?? true)
    property bool dressed: false

    function dress(): void {
        if (!dressing) {
            // Its own config comes back.
            if (dressed) {
                dressed = false;
                Quickshell.execDetached(["hyprctl", "reload", "config-only"]);
            }
            return;
        }
        const [lit, edge, width, corner] = edgeLook.split(" ");
        dressed = true;
        if (Hyprland.usingLua)
            Quickshell.execDetached(["hyprctl", "eval", `hl.config({ general = { border_size = ${width}, col = { active_border = { colors = { "rgba(${lit}ff)" }, angle = 0 }, inactive_border = { colors = { "rgba(${edge}ff)" }, angle = 0 } } }, decoration = { rounding = ${corner}, rounding_power = 2 } })`]);
        else
            Quickshell.execDetached(["hyprctl", "--batch", `keyword general:border_size ${width}; keyword general:col.active_border rgba(${lit}ff); keyword general:col.inactive_border rgba(${edge}ff); keyword decoration:rounding ${corner}; keyword decoration:rounding_power 2`]);
    }

    // The shell moves its own layers. Hyprland would fade and slide them on top of that.
    function still(): void {
        if (Hyprland.usingLua)
            Quickshell.execDetached(["hyprctl", "eval", `hl.layer_rule({ name = "chili-still", match = { namespace = "^chili-.*$" }, no_anim = true })`]);
        else
            Quickshell.execDetached(["hyprctl", "keyword", "layerrule", "noanim,^(chili-.*)$"]);
    }

    Component.onCompleted: still()

    onEdgeLookChanged: dressing_.restart()
    onDressingChanged: dressing_.restart()

    // Colours change several at a time.
    Timer {
        id: dressing_

        interval: 300
        onTriggered: root.dress()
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
