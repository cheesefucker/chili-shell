pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Networking

// What is open. A panel takes the screen for itself: the launcher, the overview, the power
// and pen menus. Popups are small, and there may be many of them at once.
Singleton {
    id: root

    property string open: ""
    property string screen: ""
    // Tab of the launcher.
    property string tab: "all"

    // Names of the open popups, and where the ones that were dragged away hang.
    property list<string> parts: []
    property var places: ({})
    // Popups that were called from the bar hang beside it, at the height of their buttons.
    property var beside: ({})
    readonly property bool besideOpen: loose.some(part => beside[part] !== undefined)
    property string partsScreen: ""
    // The group for the top edge is in the middle, the popups of the bar are beside it.
    property bool central: false
    readonly property var loose: parts.filter(part => !places[part])

    // Something was opened by the pointer, and goes away after it.
    property bool hovering: false
    // The pointer is on an edge that opens something.
    property bool edgeHovered: false
    readonly property alias justClosed: closing.running

    // What is being pulled out by a finger, from 0 to 1.
    property string pulled: ""
    property string pulledScreen: ""
    property real pull: 0

    readonly property var groups: ({
            control: ["sound", "light", "modes", "news"],
            dashboard: ["clock", "calendar", "player", "hardware", "model"]
        })
    // These share a place.
    readonly property var lists: ["wifi", "bluetooth", "models", "wallpapers"]
    readonly property var names: [...groups.control, ...groups.dashboard, ...lists]

    // The modes that this computer has.
    readonly property var modes: {
        const has = {
            wifi: Networking.devices.values.some(device => device.type === DeviceType.Wifi),
            bluetooth: SystemStatus.hasBluetooth,
            night: Tools.nightLight,
            power: Tools.powerProfiles,
            models: Tools.llama,
            recording: Tools.recorder
        };
        return ["wifi", "bluetooth", "silent", "night", "awake", "rotation", "tablet", "keyboard", "power", "models", "screenshot", "recording", "phosphor", "crt", "glitches", "vision"].filter(name => has[name] ?? true);
    }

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

    function focusedScreen(): string {
        return Hyprland.focusedMonitor?.name ?? Quickshell.screens[0].name;
    }

    function exists(part: string): bool {
        if (part === "light")
            return Daemon.brightness >= 0;
        if (part === "sound")
            return SystemStatus.sink !== null;
        if (part === "wallpapers")
            return Daemon.config.wallpaper.enabled;
        return Tools.llama || part !== "model" && part !== "models";
    }

    function groupOf(part: string): string {
        return groups.dashboard.includes(part) ? "dashboard" : "control";
    }

    function partOpen(part: string): bool {
        return parts.includes(part);
    }

    // Opens popups beside the ones that are there.
    function add(wanted: var, name: string): void {
        open = "";
        if (partsScreen !== name) {
            parts = [];
            places = {};
            partsScreen = name;
        }
        const list = wanted.some(part => lists.includes(part));
        const rest = parts.filter(part => !list || !lists.includes(part));
        parts = [...rest, ...wanted.filter(part => exists(part) && !rest.includes(part))];
        forget();
    }

    // Only what is open belongs to a button.
    function forget(): void {
        const called = {};
        for (const part in beside) {
            if (parts.includes(part))
                called[part] = beside[part];
        }
        beside = called;
    }

    // Opens or closes one popup.
    function part(name: string): void {
        if (parts.includes(name) && !hovering) {
            shut(name);
            return;
        }
        if (!loose.some(other => groups.dashboard.includes(other)))
            central = false;
        hovering = false;
        add([name], focusedScreen());
    }

    // Opens or closes a popup beside the button of the bar. There is one at a time.
    function call(name: string, middle: real): void {
        if (parts.includes(name) && !hovering && (places[name] || beside[name] !== undefined)) {
            shut(name);
            return;
        }
        const beyond = beside.modes !== undefined ? lists : [];
        parts = parts.filter(part => part === name || places[part] || beside[part] === undefined && !beyond.includes(part));
        beside = Object.assign({}, beside, {
            [name]: middle
        });
        hovering = false;
        add([name], focusedScreen());
    }

    function shut(name: string): void {
        // The list that was opened from the modes goes with them.
        const led = name === "modes" && beside.modes !== undefined ? lists : [];
        parts = parts.filter(part => part !== name && (places[part] || !led.includes(part)));
        const called = Object.assign({}, beside);
        delete called[name];
        beside = called;
        const left = Object.assign({}, places);
        delete left[name];
        places = left;
    }

    // A popup that was dragged to a place stays there until it is closed.
    function pin(name: string, place: point): void {
        places = Object.assign({}, places, {
            [name]: place
        });
    }

    // Everything returns to its place.
    function tidy(): void {
        // Only one fits beside the bar.
        const last = Object.keys(beside).pop();
        if (last !== undefined)
            beside = {
                [last]: beside[last]
            };
        places = {};
        hovering = false;
    }

    function showGroup(group: string, name: string): void {
        central = true;
        // Groups need the same room.
        parts = parts.filter(part => places[part]);
        forget();
        add(groups[group], name);
    }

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
            hovering = false;
            if (groups[panel]) {
                showGroup(panel, pulledScreen);
            } else {
                tab = "all";
                screen = pulledScreen;
                open = panel;
            }
        }
        pulled = "";
    }

    function show(panel: string): void {
        hovering = false;
        if (groups[panel]) {
            showGroup(panel, focusedScreen());
            return;
        }
        if (names.includes(panel)) {
            add([panel], focusedScreen());
            return;
        }
        // The clipboard and emoji are tabs of the launcher.
        const inside = ["clipboard", "emoji"].includes(panel);
        tab = inside ? panel : "all";
        screen = focusedScreen();
        parts = parts.filter(part => places[part]);
        open = inside ? "launcher" : panel;
    }

    function hover(panel: string, name: string): void {
        if (open !== "" || pulled !== "" || loose.length > 0)
            return;
        hovering = true;
        if (groups[panel]) {
            showGroup(panel, name);
            return;
        }
        tab = "all";
        screen = name;
        open = panel;
    }

    // Keeps what was opened by the pointer until it is closed.
    function hold(): void {
        hovering = false;
    }

    // Popups that were dragged to a place stay.
    function close(): void {
        if (loose.length > 0)
            closing.restart();
        open = "";
        parts = parts.filter(part => places[part]);
        forget();
        hovering = false;
    }

    function toggle(panel: string): void {
        if (groups[panel]) {
            if (loose.some(part => groups[panel].includes(part)))
                close();
            else
                show(panel);
            return;
        }
        if (names.includes(panel)) {
            part(panel);
            return;
        }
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
